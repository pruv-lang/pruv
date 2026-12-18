//! Resolve a profile against a Mach-O or ELF image, or check the exact names after relinking.
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: pruv-order [--strict] [--no-callees] DYLIB ENTRIES [-o ORDER]
       pruv-order [--no-callees] --verify RELINKED_DYLIB ORDER";

type Result<T> = std::result::Result<T, String>;

struct Image<'a> {
    leading: &'a [u8],
    arm_code: Option<&'a [u8]>,
    end: u64,
    page: u64,
    symbols: Vec<(u64, &'a str)>,
}

fn bytes(data: &[u8], offset: usize, len: usize) -> Result<&[u8]> {
    data.get(offset..)
        .and_then(|s| s.get(..len))
        .ok_or_else(|| "truncated binary table".into())
}

fn word(data: &[u8], offset: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(bytes(data, offset, 4)?.try_into().unwrap()) as usize)
}

fn address(data: &[u8], offset: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(
        bytes(data, offset, 8)?.try_into().unwrap(),
    ))
}

fn half(data: &[u8], offset: usize) -> Result<usize> {
    Ok(u16::from_le_bytes(bytes(data, offset, 2)?.try_into().unwrap()) as usize)
}

fn string(strings: &[u8], offset: usize) -> Result<&str> {
    let tail = strings.get(offset..).ok_or("invalid string index")?;
    let len = tail
        .iter()
        .position(|&b| b == 0)
        .ok_or("unterminated string")?;
    std::str::from_utf8(&tail[..len]).map_err(|_| "invalid symbol or section name".into())
}

fn elf_section<'a>(data: &'a [u8], header: &[u8]) -> Result<&'a [u8]> {
    let offset = usize::try_from(address(header, 24)?).map_err(|_| "invalid ELF offset")?;
    let size = usize::try_from(address(header, 32)?).map_err(|_| "invalid ELF size")?;
    bytes(data, offset, size)
}

fn elf(data: &[u8]) -> Result<Image<'_>> {
    if !data.starts_with(b"\x7fELF\x02\x01") || !matches!(half(data, 16)?, 2 | 3) {
        return Err("expected a linked little-endian ELF64 image".into());
    }
    let arm = match half(data, 18)? {
        62 => false, // EM_X86_64
        183 => true, // EM_AARCH64
        _ => return Err("unsupported ELF architecture (expected x86-64 or AArch64)".into()),
    };
    if half(data, 58)? != 64 {
        return Err("invalid ELF section header size".into());
    }
    let offset = usize::try_from(address(data, 40)?).map_err(|_| "invalid section offset")?;
    let headers = bytes(data, offset, half(data, 60)? * 64)?;
    let header = |index: usize| {
        bytes(
            headers,
            index.checked_mul(64).ok_or("bad section index")?,
            64,
        )
    };
    let names = elf_section(data, header(half(data, 62)?)?)?;
    let mut text = None;
    let mut table = None;
    for (index, h) in headers.chunks_exact(64).enumerate() {
        match (word(h, 4)?, string(names, word(h, 0)?)?) {
            (1, ".text") if address(h, 8)? & 4 != 0 => text = Some((index, h)),
            (2, ".symtab") => table = Some(h),
            _ => {}
        }
    }
    let (index, section) = text.ok_or("missing executable ELF .text")?;
    let table = table.ok_or("missing .symtab (use the unstripped first link before strip)")?;
    let strings = elf_section(data, header(word(table, 40)?)?)?;
    let entries = elf_section(data, table)?;
    if address(table, 56)? != 24 || entries.len() % 24 != 0 {
        return Err("invalid ELF64 symbol table".into());
    }
    let start = address(section, 16)?;
    let code = elf_section(data, section)?;
    let end = start
        .checked_add(code.len() as u64)
        .ok_or("bad .text size")?;
    let mut symbols = Vec::new();
    for entry in entries.chunks_exact(24) {
        // STT_FUNC in .text only, excluding undefined imports, .init, .fini and PLT.
        if entry[4] & 15 != 2 || half(entry, 6)? != index {
            continue;
        }
        let addr = address(entry, 8)?;
        let name = string(strings, word(entry, 0)?)?;
        if (start..end).contains(&addr) && !name.is_empty() {
            symbols.push((addr, name));
        }
    }
    image(symbols, start, code, 4096, arm)
}

fn image<'a>(
    mut symbols: Vec<(u64, &'a str)>,
    start: u64,
    code: &'a [u8],
    page: u64,
    arm: bool,
) -> Result<Image<'a>> {
    if symbols.is_empty() {
        return Err("no defined text symbols (use an unstripped image)".into());
    }
    symbols.sort_unstable();
    let gap = (symbols[0].0 - start) as usize;
    Ok(Image {
        leading: &code[..gap],
        arm_code: arm.then_some(&code[gap..]),
        end: start + code.len() as u64,
        page,
        symbols,
    })
}

fn parse(data: &[u8]) -> Result<Image<'_>> {
    if data.starts_with(b"\x7fELF") {
        return elf(data);
    }
    if !data.starts_with(&0xfeedfacfu32.to_le_bytes()) {
        return Err("expected thin 64-bit little-endian Mach-O or ELF64 (PE and universal binaries are unsupported)".into());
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
        let name = string(strings, word(entry, 0)?)?;
        if !name.is_empty() {
            symbols.push((addr, name));
        }
    }
    let len = usize::try_from(end - start).map_err(|_| "invalid __text length")?;
    image(
        symbols,
        start,
        bytes(data, offset, len)?,
        page,
        page == 16384,
    )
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

// Record edges in instruction order. Only exact, local function starts are
// targets. Ignore intra-function branches, imports, PLT stubs and indirect calls.
type Calls = HashMap<u64, Vec<u64>>;

fn calls(image: &Image<'_>, binary: &Path) -> Result<Calls> {
    let mut graph = Calls::new();
    let mut i = 0;
    let mut edge = |pc, target| {
        while image.symbols.get(i + 1).is_some_and(|s| s.0 <= pc) {
            i += 1;
        }
        let from = image.symbols[i].0;
        if from <= pc
            && pc < image.end
            && from != target
            && image.symbols.binary_search_by_key(&target, |s| s.0).is_ok()
        {
            graph.entry(from).or_default().push(target);
        }
    };
    if let Some(code) = image.arm_code {
        // AArch64 BL and unconditional B (tail call) use a signed imm26 scaled by 4.
        for (j, insn) in code.chunks_exact(4).enumerate() {
            let op = u32::from_le_bytes(insn.try_into().unwrap());
            if op & 0x7c00_0000 == 0x1400_0000 {
                let pc = image.symbols[0].0 + j as u64 * 4;
                let offset = ((op << 6) as i32 >> 4) as i64;
                edge(pc, pc.wrapping_add_signed(offset));
            }
        }
    } else {
        // x86 instructions have variable length. Use a disassembler rather
        // than scanning for opcode bytes inside operands.
        let path = binary.canonicalize().map_err(|e| e.to_string())?;
        let mut failure = String::new();
        for tool in ["llvm-objdump", "objdump"] {
            let output = std::process::Command::new(tool)
                .args(["-d", "--no-show-raw-insn"])
                .arg(&path)
                .env("LC_ALL", "C")
                .output();
            match output {
                Ok(out) if out.status.success() => {
                    let mut decoded = false;
                    for line in String::from_utf8_lossy(&out.stdout).lines() {
                        let Some((addr, instruction)) = line.trim().split_once(':') else {
                            continue;
                        };
                        let Ok(pc) = u64::from_str_radix(addr, 16) else {
                            continue;
                        };
                        if !(image.symbols[0].0..image.end).contains(&pc) {
                            continue;
                        }
                        decoded = true;
                        if let Some(target) = direct_target(instruction) {
                            edge(pc, target);
                        }
                    }
                    if decoded {
                        return Ok(graph);
                    }
                    failure = format!("{tool} did not decode text");
                }
                Ok(out) => failure = String::from_utf8_lossy(&out.stderr).into_owned(),
                Err(e) => failure = e.to_string(),
            }
        }
        return Err(format!("x86-64 requires llvm-objdump or objdump on PATH ({failure}). Use --no-callees to skip disassembly"));
    }
    Ok(graph)
}

fn direct_target(instruction: &str) -> Option<u64> {
    let mut words = instruction.split_whitespace();
    let mut op = words.next()?;
    if op == "addr32" {
        op = words.next()?;
    }
    if !matches!(op, "call" | "callq" | "jmp" | "jmpq") {
        return None;
    }
    u64::from_str_radix(words.next()?.trim_start_matches("0x"), 16).ok()
}

// Depth-first pre-order approximates a first invocation, not a runtime trace.
// Keep requested aliases together and visit all definitions of a local name.
fn expand<'a>(image: &Image<'a>, roots: &[&'a str], graph: &Calls) -> Vec<&'a str> {
    let mut addresses = HashMap::<_, Vec<u64>>::new();
    let mut names = HashMap::<_, Vec<&str>>::new();
    for &(addr, name) in &image.symbols {
        addresses.entry(name).or_default().push(addr);
    }
    for &name in roots {
        for &addr in &addresses[name] {
            names.entry(addr).or_default().push(name);
        }
    }
    for &(addr, name) in &image.symbols {
        names.entry(addr).or_insert_with(|| vec![name]);
    }
    let mut stack: Vec<_> = roots.iter().rev().map(|name| addresses[name][0]).collect();
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    while let Some(addr) = stack.pop() {
        for &name in &names[&addr] {
            if seen.insert(name) {
                result.push(name);
                for a in addresses[name].iter().rev() {
                    if let Some(edges) = graph.get(a) {
                        stack.extend(edges.iter().rev().copied());
                    }
                }
            }
        }
    }
    result
}

// nlist_64 has no sizes. Treat aliases as one position and bound each function
// (including alignment padding) by the next distinct start or the section end.
fn verify(image: &Image<'_>, order: &str, graph: Option<&Calls>) -> Result<()> {
    // ld can leave zero fill between the section boundary and the first
    // function. Still reject leading code omitted from the symbol table.
    let prefix_ok = image.leading.iter().all(|&byte| byte == 0);
    if !prefix_ok {
        eprintln!("nonzero bytes before the first text symbol");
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
    let mut ordered = HashSet::new();
    let mut placed_addrs = HashSet::new();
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
            ordered.insert(starts[pos]);
            if prefix_ok && pos + 1 == expected {
                placed_addrs.insert(starts[pos]);
            } else {
                contiguous = false;
            }
            max = max.max(pos);
            first = first.min(pos);
            last = Some(pos);
        }
        if contiguous {
            placed += 1;
        } else {
            eprintln!("out of place: {name} at text indices {indices:?}");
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
    if let Some(graph) = graph {
        let mut targets = HashSet::new();
        let mut stack: Vec<_> = ordered.iter().copied().collect();
        while let Some(addr) = stack.pop() {
            if let Some(edges) = graph.get(&addr) {
                stack.extend(edges.iter().copied().filter(|a| targets.insert(*a)));
            }
        }
        println!(
            "callees={} callees_placed={} callees_unordered={}",
            targets.len(),
            targets.intersection(&placed_addrs).count(),
            targets.difference(&ordered).count()
        );
    }
    if missing != 0 || placed == 0 || placed != total {
        return Err("expected a nonempty contiguous prefix of the text section in order".into());
    }
    Ok(())
}

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mut files = Vec::new();
    let mut check = false;
    let mut strict = false;
    let mut include_callees = true;
    let mut output = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return Ok(());
            }
            Some("--strict") => strict = true,
            Some("--no-callees") => include_callees = false,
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
        let graph = include_callees.then(|| calls(&image, binary)).transpose()?;
        return verify(&image, &lines, graph.as_ref());
    }
    let mut order = resolve(&image, &lines, strict)?;
    if include_callees && !order.is_empty() {
        order = expand(&image, &order, &calls(&image, binary)?);
    }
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
            arm_code: None,
            leading: &[0; 0x38],
            end: 0x1400,
            page: 16384,
            symbols: vec![(0x978, "_login"), (0x128c, "_next")],
        };
        assert!(verify(&image, "_login\n_next", None).is_ok());
        assert!(verify(&image, "_next", None).is_err());
        image.leading = &[1, 0, 0, 0];
        assert!(verify(&image, "_login\n_next", None).is_err());
    }

    #[test]
    fn generic_instances() {
        assert_eq!(generic_base("foo::<u8>::{closure#0}"), None);
        assert_eq!(generic_base("foo::<Vec<u8>>"), Some("foo"));
        let a = "__RINvC3foo3barhE";
        let b = "__RINvC3foo3barjE";
        let image = Image {
            arm_code: None,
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
            arm_code: None,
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
        assert!(verify(&image, &format!("{cb}\n{compute}"), None).is_err());
    }

    #[test]
    fn local_definitions_move_as_a_group() {
        let mut image = Image {
            arm_code: None,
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
        assert!(verify(&image, order, None).is_ok());
        image.symbols.insert(2, (6, "_gap"));
        assert!(verify(&image, order, None).is_err());
    }

    #[test]
    fn direct_calls_follow_instruction_order_once() {
        // root -> middle -> leaf -> root (cycle), then root -> other.
        let code: Vec<_> = [
            0x94000003u32,
            0x94000001,
            0xd65f03c0,
            0x14000001,
            0x97fffffc,
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
        let image = image(
            vec![(0, "root"), (8, "other"), (12, "middle"), (16, "leaf")],
            0,
            &code,
            16384,
            true,
        )
        .unwrap();
        let graph = calls(&image, Path::new("unused")).unwrap();
        assert_eq!(
            expand(&image, &["root", "leaf"], &graph),
            ["root", "middle", "leaf", "other"]
        );
        assert_eq!(direct_target("callq 0x99960 <ps_rows>"), Some(0x99960));
        assert_eq!(direct_target("jmp 7e3b0 <grow_one>"), Some(0x7e3b0));
        assert_eq!(direct_target("callq *0x123(%rip)"), None);
        assert_eq!(direct_target("jne 0x99960"), None);
    }

    #[test]
    fn rejects_other_formats_and_truncation() {
        for data in [b"MZ".as_slice(), b"\x7fELF", b"\xcf\xfa\xed\xfe"] {
            assert!(parse(data).is_err());
        }
    }
}
