//! Resolve a profile against a thin Mach-O image, or check the exact names after relinking.
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: pruv-order [--strict] DYLIB ENTRIES [-o ORDER]
       pruv-order --verify RELINKED_DYLIB ORDER";

type Result<T> = std::result::Result<T, String>;

struct Image<'a> {
    leading: &'a [u8],
    end: u64,
    page: u64,
    symbols: Vec<(u64, &'a str)>,
}

fn bytes(data: &[u8], offset: usize, len: usize) -> Result<&[u8]> {
    data.get(offset..)
        .and_then(|s| s.get(..len))
        .ok_or_else(|| "truncated Mach-O table".into())
}

fn word(data: &[u8], offset: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(bytes(data, offset, 4)?.try_into().unwrap()) as usize)
}

fn address(data: &[u8], offset: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(
        bytes(data, offset, 8)?.try_into().unwrap(),
    ))
}

fn parse(data: &[u8]) -> Result<Image<'_>> {
    if !data.starts_with(&0xfeedfacfu32.to_le_bytes()) {
        return Err("expected thin 64-bit little-endian Mach-O (ELF, PE and universal binaries are unsupported)".into());
    }
    let page = match word(data, 4)? {
        0x0100000c => 16384, // CPU_TYPE_ARM64
        0x01000007 => 4096,  // CPU_TYPE_X86_64
        _ => return Err("unsupported Mach-O architecture".into()),
    };
    let mut commands = bytes(data, 32, word(data, 20)?)?;
    let mut table = None;
    let mut text = None;
    let mut section = 0;
    for _ in 0..word(data, 16)? {
        let size = word(commands, 4)?;
        let cmd = bytes(commands, 0, size)?;
        commands = &commands[size..];
        match word(cmd, 0)? {
            0x19 => {
                // LC_SEGMENT_64, followed by section_64 records
                let mut sections = bytes(
                    cmd,
                    72,
                    word(cmd, 64)?.checked_mul(80).ok_or("bad section count")?,
                )?;
                while !sections.is_empty() {
                    section += 1;
                    if sections.starts_with(b"__text\0") && sections[16..].starts_with(b"__TEXT\0")
                    {
                        let start = address(sections, 32)?;
                        let end = start
                            .checked_add(address(sections, 40)?)
                            .ok_or("bad __text size")?;
                        text = Some((section, start, end, word(sections, 48)?));
                    }
                    sections = &sections[80..];
                }
            }
            0x02 => {
                // LC_SYMTAB
                let entries = bytes(
                    data,
                    word(cmd, 8)?,
                    word(cmd, 12)?.checked_mul(16).ok_or("bad symbol count")?,
                )?;
                let strings = bytes(data, word(cmd, 16)?, word(cmd, 20)?)?;
                table = Some((entries, strings));
            }
            _ => {}
        }
    }
    let (index, start, end, offset) = text.ok_or("missing __TEXT,__text")?;
    let (entries, strings) = table.ok_or("missing LC_SYMTAB (use an unstripped dylib)")?;
    let mut symbols = Vec::new();
    for entry in entries.chunks_exact(16) {
        // nlist_64: reject STAB and non-N_SECT records, keep both local and external definitions.
        if entry[4] & 0xee != 0x0e || entry[5] as usize != index {
            continue;
        }
        let addr = address(entry, 8)?;
        if !(start..end).contains(&addr) {
            continue;
        }
        let string = strings
            .get(word(entry, 0)?..)
            .ok_or("invalid string index")?;
        let len = string
            .iter()
            .position(|&b| b == 0)
            .ok_or("unterminated symbol")?;
        let name = std::str::from_utf8(&string[..len]).map_err(|_| "invalid symbol name")?;
        if !name.is_empty() {
            symbols.push((addr, name));
        }
    }
    if symbols.is_empty() {
        return Err("no defined __text symbols (use an unstripped dylib)".into());
    }
    symbols.sort_unstable_by_key(|s| s.0);
    let gap = usize::try_from(symbols[0].0 - start).map_err(|_| "invalid __text prefix")?;
    Ok(Image {
        leading: bytes(data, offset, gap)?,
        end,
        page,
        symbols,
    })
}

fn normalize(name: &str) -> String {
    // Alternate formatting omits legacy hashes and v0 crate disambiguators,
    // including those nested inside type arguments and back-references.
    match rustc_demangle::try_demangle(name) {
        Ok(symbol) => {
            let path = format!("{symbol:#}");
            // v0 formats inherent methods as <crate::Type>::method.
            if let Some((ty, method)) = path.strip_prefix('<').and_then(|p| p.split_once(">::")) {
                if !ty.contains(" as ") {
                    return format!("{ty}::{method}");
                }
            }
            path
        }
        Err(_) => name.to_owned(),
    }
}

#[derive(Debug, PartialEq)]
enum Entry {
    Path(String),
    Export(String),
}

fn entry(line: &str) -> Result<Option<Entry>> {
    let mut line = line.trim();
    // v0 namespaces include {K#0}, {closure#0}, {shim:name#0}, etc.
    let mut depth = 0usize;
    let mut boundary = true;
    for (i, ch) in line.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '#' if boundary && depth == 0 => {
                line = line[..i].trim_end();
                break;
            }
            _ => {}
        }
        boundary = ch.is_whitespace();
    }
    if line.is_empty() {
        return Ok(None);
    }
    if line.starts_with('@') {
        let mut words = line.split_whitespace();
        return match (words.next(), words.next(), words.next()) {
            (Some("@export"), Some(name), None) => Ok(Some(Entry::Export(name.into()))),
            _ => Err(format!("expected @export NAME, got {line}")),
        };
    }
    Ok(Some(Entry::Path(normalize(line))))
}

// Mirrors modules::encode_stem for public functions in explicit child modules.
fn source_name(name: &str) -> Option<&str> {
    let (count, mut rest) = name.strip_prefix("pruv_m_f_")?.split_once('_')?;
    for _ in 1..count.parse::<usize>().ok()? {
        let (len, suffix) = rest.split_once('_')?;
        rest = suffix
            .get(len.parse::<usize>().ok()?..)?
            .strip_prefix('_')?;
    }
    let (len, leaf) = rest.split_once('_')?;
    (len.parse::<usize>().ok()? == leaf.len()).then_some(leaf)
}

// Use the emitter's forward conversion: reversing camel case loses acronyms and digits.
fn js_name(name: &str) -> String {
    let name = source_name(name).unwrap_or(name);
    if name == "pruv_ident_ref" {
        return "ref".into();
    }
    let mut upper = false;
    name.chars()
        .filter_map(|c| {
            let next = if upper { c.to_ascii_uppercase() } else { c };
            upper = c == '_';
            (!upper).then_some(next)
        })
        .collect()
}

fn wrapper(path: &str) -> Option<&str> {
    if let Some(callback) = path.strip_suffix("_c_callback") {
        return callback
            .rsplit_once("::pruv_node::export_")
            .map(|(_, name)| name);
    }
    if !path.ends_with(" as napi::task::Task>::compute")
        && !path.ends_with(" as napi::task::Task>::resolve")
    {
        return None;
    }
    let (module, job) = path.strip_prefix('<')?.split_once("::pruv_node::")?;
    let closure = job
        .strip_prefix("Job<")
        .or_else(|| job.strip_prefix("OutputJob<"))?;
    let export = closure
        .strip_prefix(module)?
        .strip_prefix("::pruv_node::export_")?;
    export.split_once("::{closure").map(|(name, _)| name)
}

// Index a generic function by its base path too. A closure inside foo::<T>
// has its own symbol and must not be selected by a request for foo.
fn generic_base(path: &str) -> Option<&str> {
    let mut depth = 0;
    for (i, c) in path.strip_suffix('>')?.char_indices().rev() {
        match c {
            '>' if !path[..i].ends_with('-') => depth += 1,
            '<' if depth == 0 => return path[..i].strip_suffix("::"),
            '<' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn resolve<'a>(image: &Image<'a>, lines: &str, strict: bool) -> Result<Vec<&'a str>> {
    let mut paths = HashMap::<String, Vec<&str>>::new();
    let mut exports = HashMap::<String, Vec<&str>>::new();
    for &(_, raw) in &image.symbols {
        let path = normalize(raw);
        if let Some(name) = wrapper(&path) {
            exports.entry(js_name(name)).or_default().push(raw);
            exports
                .entry(format!("export_{name}"))
                .or_default()
                .push(raw);
            if path.ends_with("_c_callback") {
                let krate = path.split("::").next().unwrap();
                paths
                    .entry(format!("{krate}::export_{name}_c_callback"))
                    .or_default()
                    .push(raw);
            }
        }
        if let Some(base) = generic_base(&path) {
            paths.entry(base.into()).or_default().push(raw);
        }
        paths.entry(path).or_default().push(raw);
    }
    let mut seen = HashSet::new();
    let mut order = Vec::new();
    let mut missing = 0;
    for (i, line) in lines.lines().enumerate() {
        let matches = match entry(line)? {
            None => continue,
            Some(Entry::Path(path)) => paths.get(&path),
            Some(Entry::Export(name)) => exports.get(&name),
        };
        if let Some(names) = matches {
            order.extend(names.iter().copied().filter(|name| seen.insert(*name)));
        } else {
            eprintln!("unmatched entry at line {}: {line}", i + 1);
            missing += 1;
        }
    }
    if strict && missing > 0 {
        return Err(format!("{missing} unmatched entries"));
    }
    Ok(order)
}

// nlist_64 has no sizes. Treat aliases as one position and bound each function
// (including alignment padding) by the next distinct start or the section end.
fn verify(image: &Image<'_>, order: &str) -> Result<()> {
    // ld can leave zero fill between the section boundary and the first
    // function. Still reject leading code omitted from the symbol table.
    let prefix_ok = image.leading.iter().all(|&byte| byte == 0);
    if !prefix_ok {
        eprintln!("nonzero bytes before the first __text symbol");
    }
    let mut starts = Vec::new();
    // One order-file name can move several local definitions, e.g.
    // _OUTLINED_FUNCTION_0 in different object files.
    let mut positions = HashMap::<_, Vec<usize>>::new();
    for &(addr, name) in &image.symbols {
        if starts.last() != Some(&addr) {
            starts.push(addr);
        }
        positions.entry(name).or_default().push(starts.len() - 1);
    }
    let mut missing = 0;
    let mut placed = 0;
    let mut expected = 0;
    let mut total = 0;
    let mut first = usize::MAX;
    let mut last = None;
    let mut max = 0;
    for name in order.lines().map(str::trim).filter(|line| !line.is_empty()) {
        total += 1;
        let Some(indices) = positions.get(name) else {
            eprintln!("missing: {name}");
            missing += 1;
            continue;
        };
        let mut contiguous = prefix_ok;
        for &pos in indices {
            if last != Some(pos) {
                expected += 1;
            }
            contiguous &= pos + 1 == expected;
            max = max.max(pos);
            first = first.min(pos);
            last = Some(pos);
        }
        if contiguous {
            placed += 1;
        } else {
            eprintln!("out of place: {name} at __text indices {indices:?}");
        }
    }
    let pages = if last.is_some() {
        let end = starts.get(max + 1).copied().unwrap_or(image.end);
        (end - 1) / image.page - starts[first] / image.page + 1
    } else {
        0
    };
    println!(
        "placed={placed} missing={missing} pages={pages} page_size={}",
        image.page
    );
    if missing != 0 || placed == 0 || placed != total {
        return Err("expected a nonempty contiguous prefix of __text in order".into());
    }
    Ok(())
}

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mut files = Vec::new();
    let mut check = false;
    let mut strict = false;
    let mut output = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return Ok(());
            }
            Some("--strict") => strict = true,
            Some("--verify") => check = true,
            Some("-o") => output = Some(args.next().ok_or(USAGE)?),
            Some(flag) if flag.starts_with('-') => return Err(USAGE.into()),
            _ => files.push(arg),
        }
    }
    let [binary, list] = files.as_slice() else {
        return Err(USAGE.into());
    };
    if check && (strict || output.is_some()) {
        return Err(USAGE.into());
    }
    let binary = Path::new(binary);
    let list = Path::new(list);
    let data = fs::read(binary).map_err(|e| format!("{}: {e}", binary.display()))?;
    let image = parse(&data).map_err(|e| format!("{}: {e}", binary.display()))?;
    let lines = fs::read_to_string(list).map_err(|e| format!("{}: {e}", list.display()))?;
    if check {
        return verify(&image, &lines);
    }
    let order = resolve(&image, &lines, strict)?;
    let mut out: Box<dyn Write> = match output {
        Some(file) => Box::new(fs::File::create(&file).map_err(|e| format!("{file:?}: {e}"))?),
        None => Box::new(io::stdout().lock()),
    };
    for name in order {
        writeln!(out, "{name}").map_err(|e| e.to_string())?;
    }
    out.flush().map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pruv-order: {error}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_names() {
        assert_eq!(normalize("_ZN3foo3bar17h0123456789abcdefE"), "foo::bar");
        assert_eq!(normalize("__ZN3foo3bar17hfedcba9876543210E"), "foo::bar");
        assert_eq!(
            normalize("_RNvMsT_NtCsdnanKjkF2cC_3std7processNtB5_5Child4kill"),
            "std::process::Child::kill"
        );
        assert_eq!(
            normalize("__RNvCs123_3foo3bar"),
            normalize("_RNvCs321_3foo3bar")
        );
        assert_eq!(normalize("_OUTLINED_FUNCTION_0"), "_OUTLINED_FUNCTION_0");
    }

    #[test]
    fn profile_lines() {
        assert_eq!(entry("  # only").unwrap(), None);
        assert_eq!(
            entry(" @export runCommand # first ").unwrap(),
            Some(Entry::Export("runCommand".into()))
        );
        assert_eq!(
            entry(" foo::bar ").unwrap(),
            Some(Entry::Path("foo::bar".into()))
        );
        assert!(entry("@export").is_err());
        assert!(entry("@export a b").is_err());
        assert_eq!(js_name("pruv_m_f_2_1_x_11_run_command"), "runCommand");
    }

    #[test]
    fn namespace_ordinals_are_not_comments() {
        // rustc-demangle prints C and S as closure and shim, and preserves
        // every other uppercase namespace letter, with an optional name.
        for ns in 'A'..='Z' {
            for suffix in ["0", "s_3bar"] {
                let symbol = normalize(&format!("__RN{ns}C3foo{suffix}"));
                assert!(symbol.contains('#'), "{symbol}");
                assert_eq!(
                    entry(&format!(" {symbol}\t# note")).unwrap(),
                    Some(Entry::Path(symbol))
                );
            }
        }
        for path in [
            "QUEUE::{K#0}::{closure#0}",
            "a::{constant#0}::{impl#1}",
            "a::{shim:some name #2}",
            "a#tag",
        ] {
            assert_eq!(
                entry(&format!("{path} # comment")).unwrap(),
                Some(Entry::Path(path.into()))
            );
        }
        assert_eq!(entry("  # comment").unwrap(), None);
    }

    #[test]
    fn zero_filled_prefix_before_first_function() {
        let mut image = Image {
            leading: &[0; 0x38],
            end: 0x1400,
            page: 16384,
            symbols: vec![(0x978, "_login"), (0x128c, "_next")],
        };
        assert!(verify(&image, "_login\n_next").is_ok());
        assert!(verify(&image, "_next").is_err());
        image.leading = &[1, 0, 0, 0];
        assert!(verify(&image, "_login\n_next").is_err());
    }

    #[test]
    fn generic_instances() {
        assert_eq!(generic_base("foo::<u8>::{closure#0}"), None);
        assert_eq!(generic_base("foo::<Vec<u8>>"), Some("foo"));
        let a = "__RINvC3foo3barhE";
        let b = "__RINvC3foo3barjE";
        let image = Image {
            leading: &[],
            end: 20,
            page: 16,
            symbols: vec![(0, b), (12, a)],
        };
        assert_eq!(resolve(&image, "foo::bar", true).unwrap(), [b, a]);
        assert_eq!(resolve(&image, "foo::bar::<u8>", true).unwrap(), [a]);
    }

    #[test]
    fn wrappers_and_order() {
        let cb =
            "__RNvNtNtCs92Lvdk1oL3d_14processes_pruv3run9pruv_node29export_run_command_c_callback";
        let compute = "__RNvXs1_NtNtCs92Lvdk1oL3d_14processes_pruv3run9pruv_nodeINtB5_3JobNCNvB5_18export_run_command0ENtNtCsc9eSospY3pU_4napi4task4Task7computeB9_";
        let resolve_job = compute
            .replace("3Job", "9OutputJob")
            .replace("7compute", "7resolve");
        let image = Image {
            leading: &[],
            end: 20,
            page: 16384,
            symbols: vec![(0, cb), (4, "_other"), (8, compute), (12, &resolve_job)],
        };
        for name in ["runCommand", "export_run_command"] {
            let list =
                format!("_other\n@export {name}\nprocesses_pruv::export_run_command_c_callback");
            assert_eq!(
                resolve(&image, &list, true).unwrap(),
                ["_other", cb, compute, &resolve_job]
            );
        }
        assert!(resolve(&image, "@export run", true).is_err());
        assert!(verify(&image, &format!("{cb}\n{compute}")).is_err());
    }

    #[test]
    fn local_definitions_move_as_a_group() {
        let mut image = Image {
            leading: &[],
            end: 20,
            page: 16,
            symbols: vec![
                (0, "_a"),
                (4, "_local"),
                (8, "_local"),
                (12, "_b"),
                (12, "_alias"),
            ],
        };
        let order = "_a\n_local\n_b\n_alias";
        assert!(verify(&image, order).is_ok());
        image.symbols.insert(2, (6, "_gap"));
        assert!(verify(&image, order).is_err());
    }

    #[test]
    fn rejects_other_formats_and_truncation() {
        for data in [b"MZ".as_slice(), b"\x7fELF", b"\xcf\xfa\xed\xfe"] {
            assert!(parse(data).is_err());
        }
    }
}
