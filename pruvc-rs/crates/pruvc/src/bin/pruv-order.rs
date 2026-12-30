//! Resolve a profile against a Mach-O or ELF image, or check the exact names after relinking.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str =
    "usage: pruv-order [--strict] [--callees | --no-callees] DYLIB ENTRIES [-o ORDER]
       pruv-order [--callees | --no-callees] --verify RELINKED_DYLIB ORDER
       Direct callees default to off for Mach-O and on for ELF.";

const ELF_MAGIC: &[u8] = b"\x7fELF";

type Result<T> = std::result::Result<T, String>;

struct Image<'a> {
    start: u64,
    code: &'a [u8],
    arm: bool,
    alignment: u64,
    // Includes unnamed starts so adjacent symbols cannot hide a function.
    functions: Vec<std::ops::Range<u64>>,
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
    let mut sizes = BTreeMap::<u64, u64>::new();
    let mut symbols = Vec::new();
    for entry in entries.chunks_exact(24) {
        // STT_FUNC in .text only, excluding undefined imports, .init, .fini and PLT.
        if entry[4] & 15 != 2 || half(entry, 6)? != index {
            continue;
        }
        let addr = address(entry, 8)?;
        let name = string(strings, word(entry, 0)?)?;
        if (start..end).contains(&addr) {
            let size = address(entry, 16)?;
            let bound = sizes.entry(addr).or_default();
            *bound = (*bound).max(size);
            if !name.is_empty() {
                symbols.push((addr, name));
            }
        }
    }
    image(
        symbols,
        sizes,
        start,
        code,
        4096,
        arm,
        address(section, 48)?,
    )
}

fn image<'a>(
    mut symbols: Vec<(u64, &'a str)>,
    mut sizes: BTreeMap<u64, u64>,
    start: u64,
    code: &'a [u8],
    page: u64,
    arm: bool,
    alignment: u64,
) -> Result<Image<'a>> {
    if symbols.is_empty() {
        return Err("no defined text symbols (use an unstripped image)".into());
    }
    symbols.sort_unstable();
    if sizes.is_empty() {
        sizes.extend(symbols.iter().map(|&(addr, _)| (addr, 0)));
    }
    // st_size == 0 means unknown. Mach-O nlist has no size either.
    // In both cases the next function start is the tightest known bound.
    let mut next = start + code.len() as u64;
    let mut functions = Vec::with_capacity(sizes.len());
    for (addr, size) in sizes.into_iter().rev() {
        let len = if size == 0 {
            next - addr
        } else {
            size.min(next - addr)
        };
        functions.push(addr..addr + len);
        next = addr;
    }
    functions.reverse();
    Ok(Image {
        start,
        code,
        arm,
        alignment,
        functions,
        page,
        symbols,
    })
}

// LC_FUNCTION_STARTS uses ULEB128 deltas relative to __TEXT.vmaddr.
fn mach_starts(
    mut data: &[u8],
    mut addr: u64,
    text: std::ops::Range<u64>,
) -> Result<BTreeMap<u64, u64>> {
    let mut starts = BTreeMap::new();
    while !data.is_empty() {
        let mut delta = 0;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = data.split_first().ok_or("truncated LC_FUNCTION_STARTS")?;
            data = rest;
            if shift == 63 && byte > 1 {
                return Err("invalid function delta".into());
            }
            delta |= u64::from(byte & 127) << shift;
            if byte < 128 {
                break;
            }
        }
        if delta == 0 {
            break;
        }
        addr = addr.checked_add(delta).ok_or("invalid function start")?;
        if text.contains(&addr) {
            starts.insert(addr, 0);
        }
    }
    Ok(starts)
}

fn parse(data: &[u8]) -> Result<Image<'_>> {
    if data.starts_with(ELF_MAGIC) {
        return elf(data);
    }
    if !data.starts_with(&0xfeedfacfu32.to_le_bytes()) {
        return Err("expected thin 64-bit little-endian Mach-O or ELF64 (PE and universal binaries are unsupported)".into());
    }
    if !matches!(word(data, 12)?, 2 | 6 | 8) {
        return Err("expected a linked Mach-O executable, dylib or bundle".into());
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
    let mut deltas = &[][..];
    for _ in 0..word(data, 16)? {
        let size = word(commands, 4)?;
        let cmd = bytes(commands, 0, size)?;
        commands = &commands[size..];
        match word(cmd, 0)? {
            0x26 => deltas = bytes(data, word(cmd, 8)?, word(cmd, 12)?)?,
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
                        text = Some((section, start, end, word(sections, 48)?, address(cmd, 24)?));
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
    let (index, start, end, offset, base) = text.ok_or("missing __TEXT,__text")?;
    let starts = mach_starts(deltas, base, start..end)?;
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
        // Skip temporary labels on images without function-start metadata.
        let function = if starts.is_empty() {
            !name.starts_with('L') && !name.starts_with("ltmp")
        } else {
            starts.contains_key(&addr)
        };
        if function && !name.is_empty() {
            symbols.push((addr, name));
        }
    }
    let len = usize::try_from(end - start).map_err(|_| "invalid __text length")?;
    image(
        symbols,
        starts,
        start,
        bytes(data, offset, len)?,
        page,
        page == 16384,
        1,
    )
}

fn normalize(name: &str) -> String {
    // Alternate formatting omits legacy hashes and v0 crate disambiguators.
    let path = match rustc_demangle::try_demangle(name) {
        Ok(symbol) => format!("{symbol:#}"),
        Err(_) => name.to_owned(),
    };
    // Apply the same inherent-method spelling to profile paths and symbols.
    if path.starts_with('<') {
        if let Some(end) = closing_angle(&path) {
            let ty = &path[1..end];
            if !ty.contains(" as ") && path[end + 1..].starts_with("::") {
                return format!("{ty}{}", &path[end + 1..]);
            }
        }
    }
    path
}

// Ignore arrows and character literals, but keep lifetime syntax intact.
fn closing_angle(path: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut chars = path.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\'' => {
                let mut look = chars.clone();
                if let Some((_, ch)) = look.next() {
                    if ch == '\\' {
                        look.next();
                    }
                    if let Some((_, '\'')) = look.next() {
                        chars = look;
                    }
                }
            }
            '<' => depth += 1,
            '>' if !path[..i].ends_with('-') => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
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
    Ok(Some(Entry::Path(line.into())))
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

// Keep the full module path inside a demangled generic, reference, array or tuple.
fn module_key(prefix: &str) -> &str {
    prefix
        .rsplit(['<', ' ', ',', '&', '[', '(', ';'])
        .next()
        .unwrap_or(prefix)
}

fn export_parts(path: &str) -> Option<(&str, &str)> {
    let (prefix, name) = path.split_once("::pruv_node::export_")?;
    Some((module_key(prefix), name))
}

fn wrapper(path: &str) -> Option<&str> {
    if let Some(callback) = path.strip_suffix("_c_callback") {
        return export_parts(callback).map(|(_, name)| name);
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
    let (owner, export) = export_parts(closure)?;
    if owner != module {
        return None;
    }
    export.split_once("::{closure").map(|(name, _)| name)
}

// Index a generic function by its base path too. A closure inside foo::<T>
// has its own symbol and must not be selected by a request for foo.
fn generic_base(path: &str) -> Option<&str> {
    if !path.ends_with('>') {
        return None;
    }
    let mut offset = 0;
    while let Some(i) = path[offset..].find("::<") {
        let base = offset + i;
        let start = base + 2;
        offset = start + closing_angle(&path[start..])? + 1;
        if offset == path.len() {
            return Some(&path[..base]);
        }
    }
    None
}

fn resolve<'a>(image: &Image<'a>, lines: &str, strict: bool) -> Result<Vec<&'a str>> {
    let mut exact = HashMap::new();
    let mut paths = HashMap::<String, Vec<&str>>::new();
    let mut exports = HashMap::<String, Vec<&str>>::new();
    for &(_, raw) in &image.symbols {
        exact.insert(raw, raw);
        let path = normalize(raw);
        if let Some(name) = wrapper(&path) {
            exports.entry(js_name(name)).or_default().push(raw);
            exports
                .entry(format!("export_{name}"))
                .or_default()
                .push(raw);
            if let Some(leaf) = source_name(name) {
                exports
                    .entry(format!("export_{leaf}"))
                    .or_default()
                    .push(raw);
            }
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
            Some(Entry::Path(path)) => {
                if let Some(&raw) = exact.get(path.as_str()) {
                    if seen.insert(raw) {
                        order.push(raw);
                    }
                    continue;
                }
                paths.get(&normalize(&path))
            }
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
    if order.is_empty() {
        return Err("no entries matched any function".into());
    }
    Ok(order)
}

// Record edges in instruction order. Only exact, local function starts are
// targets. Ignore intra-function branches, imports, PLT stubs and indirect calls.
type Calls = HashMap<u64, Vec<u64>>;

fn calls(image: &Image<'_>, binary: &Path) -> Result<Calls> {
    let mut graph = Calls::new();
    let mut edge = |from, target| {
        if from != target && image.symbols.binary_search_by_key(&target, |s| s.0).is_ok() {
            graph.entry(from).or_default().push(target);
        }
    };
    if image.arm {
        // AArch64 BL and unconditional B (tail call) use a signed imm26 scaled by 4.
        for f in &image.functions {
            let code =
                &image.code[(f.start - image.start) as usize..(f.end - image.start) as usize];
            for (j, insn) in code.chunks_exact(4).enumerate() {
                let op = u32::from_le_bytes(insn.try_into().unwrap());
                if op & 0x7c00_0000 == 0x1400_0000 {
                    let pc = f.start + j as u64 * 4;
                    let offset = ((op << 6) as i32 >> 4) as i64;
                    edge(f.start, pc.wrapping_add_signed(offset));
                }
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
                    let mut funcs = image.functions.iter().peekable();
                    for line in String::from_utf8_lossy(&out.stdout).lines() {
                        let Some((addr, instruction)) = line.trim().split_once(':') else {
                            continue;
                        };
                        let Ok(pc) = u64::from_str_radix(addr, 16) else {
                            continue;
                        };
                        while funcs.peek().is_some_and(|f| pc >= f.end) {
                            funcs.next();
                        }
                        let Some(f) = funcs.peek().filter(|f| f.contains(&pc)) else {
                            continue;
                        };
                        decoded = true;
                        if let Some(target) = direct_target(instruction) {
                            edge(f.start, target);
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
    while matches!(
        op,
        "addr32" | "bnd" | "data16" | "notrack" | "rep" | "repz" | "repnz" | "cs" | "ds"
    ) {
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

// A linked ELF does not retain the alignment of each input section. Bound
// fill by both the output section alignment and the next address's alignment.
fn padding(mut gap: &[u8], next: u64, image: &Image<'_>) -> bool {
    if gap.is_empty() {
        return true;
    }
    let alignment = image.alignment.min(next & next.wrapping_neg());
    if gap.len() as u64 >= alignment {
        return false;
    }
    if gap.iter().all(|&b| b == 0) {
        return true;
    }
    if image.arm {
        return gap.len() % 4 == 0 && gap.chunks_exact(4).all(|op| op == [0x1f, 0x20, 0x03, 0xd5]);
    }
    // lld fills executable x86 sections with INT3. Also accept standard
    // assembler NOP sequences, including operand-size and segment prefixes.
    while !gap.is_empty() {
        if gap[0] == 0xcc {
            gap = &gap[1..];
            continue;
        }
        while matches!(gap.first(), Some(0x66 | 0x2e)) {
            gap = &gap[1..];
        }
        gap = match gap {
            [0x90, rest @ ..]
            | [0x0f, 0x1f, 0x00, rest @ ..]
            | [0x0f, 0x1f, 0x40, 0, rest @ ..]
            | [0x0f, 0x1f, 0x44, 0, 0, rest @ ..]
            | [0x0f, 0x1f, 0x80, 0, 0, 0, 0, rest @ ..]
            | [0x0f, 0x1f, 0x84, 0, 0, 0, 0, 0, rest @ ..] => rest,
            _ => return false,
        };
    }
    true
}

fn verify(image: &Image<'_>, order: &str, graph: Option<&Calls>) -> Result<()> {
    let funcs = &image.functions;
    // ld can leave leading zero fill before the first function.
    let prefix_ok = image.code[..(funcs[0].start - image.start) as usize]
        .iter()
        .all(|&byte| byte == 0);
    if !prefix_ok {
        eprintln!("nonzero bytes before the first text symbol");
    }
    // One order-file name can move several local definitions, e.g.
    // _OUTLINED_FUNCTION_0 in different object files.
    let mut positions = HashMap::<_, Vec<usize>>::new();
    let mut pos = 0;
    for &(addr, name) in &image.symbols {
        while funcs[pos].start < addr {
            pos += 1;
        }
        positions.entry(name).or_default().push(pos);
    }
    let mut missing = 0;
    let mut placed = 0;
    let mut ordered = HashSet::new();
    let mut placed_addrs = HashSet::new();
    let mut total = 0;
    let mut first = usize::MAX;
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
            let addr = funcs[pos].start;
            // Charge each address one slot, even if another name spans
            // multiple definitions before we see an alias of this one.
            if ordered.insert(addr) {
                let mut valid = prefix_ok && pos + 1 == ordered.len();
                if pos > 0 {
                    let end = funcs[pos - 1].end;
                    let gap =
                        &image.code[(end - image.start) as usize..(addr - image.start) as usize];
                    if !padding(gap, addr, image) {
                        eprintln!("gap before {name}: {end:#x}..{addr:#x}");
                        valid = false;
                    }
                }
                if valid {
                    placed_addrs.insert(addr);
                }
            }
            contiguous &= placed_addrs.contains(&addr);
            max = max.max(pos);
            first = first.min(pos);
        }
        if contiguous {
            placed += 1;
        } else {
            eprintln!("out of place: {name} at text indices {indices:?}");
        }
    }
    let pages = if !ordered.is_empty() {
        (funcs[max].end - 1) / image.page - funcs[first].start / image.page + 1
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

// The loader calls constructors and napi-rs walks registration tables via
// function pointers. Neither edge appears in the direct-call graph. Group
// these roots with their runtime dispatch and lazy registration storage.
fn registration(path: &str) -> bool {
    path == "napi_register_module_v1"
        || path.contains("::_napi_rs_internal_register_")
        || path.contains("::__CTOR_PRIVATE_REF::")
        || path.contains("::__ctor_private_inner::")
        || path.ends_with("::ARGV_INIT_ARRAY::init_wrapper")
        || path.ends_with("::pruv_node::output_alarm::load")
        || path.starts_with("napi::bindgen_runtime::module_register::")
        || path.starts_with("napi::bindgen_runtime::env_registration::")
        || path.starts_with("napi::error::probe_get_own_property_descriptor")
        || path == "napi::error::type_without_coercion"
        || path.ends_with("::thread_local::destructors::linux_like::register")
        || path.ends_with("::once::futex::Once::call")
        || path.ends_with("::RawVecInner::finish_grow")
        || path.contains("::RawTableInner::fallible_with_capacity")
        || ((path.contains("napi_sys::") || path.contains("napi::bindgen_runtime::"))
            && (path.contains("::LazyLock<")
                || path.ends_with("::default")
                || path.contains("::reserve_rehash")
                || path.ends_with("::grow_one")))
}

// Thin LTO leaves calls through the GOT, task vtables and JS callbacks that
// a direct branch walk cannot see. Select runtime families by Rust path,
// never by the exported JS name or by an address from a previous link.
fn process_runtime(path: &str) -> bool {
    path.starts_with("std::sys::process::")
        || path.starts_with("std::process::Child::")
        || path.starts_with("std::process::Command::")
        || path.contains("::Timespec::now")
        || path.contains("::time::Instant")
        || path == "std::env::vars_os"
        || path.ends_with("::pipe::unix::pipe")
        || path.contains("::ffi::c_str::CString")
        || (path.contains("::btree::map::") && path.contains("::os_str::OsString"))
        || (path.contains("::RawVec<")
            && (path.contains("::os_str::OsString")
                || path.contains("<*const i8>")
                || path.contains("<&str>")))
        || path == "core::str::converts::from_utf8"
        || path.contains("::pruv_impl::pruv_g6_proc_args_push")
        || path.contains("::pruv_node::PruvExternalString")
        || path.contains("napi::async_work::settle_mode::")
        || path.starts_with("napi::async_work::promise::")
        || path.contains("napi::bindgen_runtime::native_borrow::")
        || path.starts_with("napi::bindgen_runtime::js_values::string::")
        || path.ends_with("FromNapiValue>::from_napi_value")
}

fn launch_order<'a>(image: &Image<'a>, order: Vec<&'a str>, edges: &Calls) -> Vec<&'a str> {
    if order.is_empty()
        || !image
            .symbols
            .iter()
            .any(|&(_, s)| s == "napi_register_module_v1")
    {
        return order;
    }
    let mut startup = Vec::new();
    let mut modules = HashSet::new();
    let mut launch = Vec::new();
    let mut callbacks = Vec::new();
    for &(_, raw) in &image.symbols {
        let path = normalize(raw);
        if registration(&path) {
            startup.push(raw);
        } else if let Some((module, _)) = path.split_once("::pruv_node::reactor::") {
            if path.ends_with("::wake")
                || path.ends_with("::timer")
                || path.ends_with("::Active::drive")
            {
                modules.insert(module_key(module).to_owned());
                callbacks.push(raw);
            }
        } else if path.contains("::pruv_impl::pruv_ready_") {
            callbacks.push(raw);
        }
    }
    if !callbacks.is_empty() {
        for &(_, raw) in &image.symbols {
            let path = normalize(raw);
            if process_runtime(&path)
                || export_parts(&path).is_some_and(|(owner, _)| modules.contains(owner))
            {
                launch.push(raw);
            }
        }
        startup.extend(launch);
    }
    // Keep registration and process helpers as individual roots. Expanding
    // their transitive callees pulls cold allocation and error paths into
    // the hot prefix. Only profile roots and reactor callbacks need a walk.
    startup.extend(order);
    if !callbacks.is_empty() {
        startup.extend(expand(image, &callbacks, edges));
    }
    let mut seen = HashSet::new();
    startup.retain(|name| seen.insert(*name));
    startup
}

fn profile_order<'a>(
    image: &Image<'a>,
    roots: Vec<&'a str>,
    graph: Option<&Calls>,
    strict: bool,
    elf: bool,
) -> Vec<&'a str> {
    let Some(edges) = graph else { return roots };
    let order = expand(image, &roots, edges);
    if elf && !strict {
        launch_order(image, order, edges)
    } else {
        order
    }
}

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mut files = Vec::new();
    let mut check = false;
    let mut strict = false;
    let mut include_callees = None;
    let mut output = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return Ok(());
            }
            Some("--strict") => strict = true,
            Some("--callees") if include_callees != Some(false) => include_callees = Some(true),
            Some("--no-callees") if include_callees != Some(true) => include_callees = Some(false),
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
    let elf = data.starts_with(ELF_MAGIC);
    let include_callees = include_callees.unwrap_or(elf);
    let lines = fs::read_to_string(list).map_err(|e| format!("{}: {e}", list.display()))?;
    if check {
        let graph = include_callees.then(|| calls(&image, binary)).transpose()?;
        return verify(&image, &lines, graph.as_ref());
    }
    let roots = resolve(&image, &lines, strict)?;
    let graph = include_callees.then(|| calls(&image, binary)).transpose()?;
    let order = profile_order(&image, roots, graph.as_ref(), strict, elf);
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

    fn fixture(symbols: Vec<(u64, &str)>) -> Image<'_> {
        image(symbols, BTreeMap::new(), 0, &[0; 20], 16, true, 4).unwrap()
    }

    #[test]
    fn mach_function_starts_exclude_interior_labels() {
        // Two functions. The first branches to an internal label, then to
        // the second function. The label must not split the first function.
        let mut data = [0u8; 340];
        let put = |buf: &mut [u8], offset, value: u32| {
            buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        };
        for (offset, value) in [
            (0, 0xfeedfacf),
            (4, 0x0100000c),
            (12, 6),
            (16, 3),
            (20, 192),
            // LC_SEGMENT_64, __text at vmaddr 0x1100, file offset 224.
            (32, 0x19),
            (36, 152),
            (56, 0x1000),
            (96, 1),
            (136, 0x1100),
            (144, 12),
            (152, 224),
            // LC_SYMTAB and LC_FUNCTION_STARTS
            (184, 2),
            (188, 24),
            (192, 240),
            (196, 3),
            (200, 288),
            (204, 32),
            (208, 0x26),
            (212, 16),
            (216, 320),
            (220, 4),
            (224, 0x14000001),
            (228, 0x94000001),
            (232, 0xd65f03c0),
        ] {
            put(&mut data, offset, value);
        }
        data[104..110].copy_from_slice(b"__text");
        data[120..126].copy_from_slice(b"__TEXT");
        for (i, name) in [1, 7, 13].into_iter().enumerate() {
            let off = 240 + i * 16;
            put(&mut data, off, name);
            put(&mut data, off + 4, 0x10e);
            put(&mut data, off + 8, 0x1100 + i as u32 * 4);
        }
        data[288..307].copy_from_slice(b"\0_root\0inner\0_leaf\0");
        data[320..324].copy_from_slice(&[0x80, 2, 8, 0]);
        let img = parse(&data).unwrap();
        assert_eq!(img.symbols, [(0x1100, "_root"), (0x1108, "_leaf")]);
        assert_eq!(calls(&img, Path::new("unused")).unwrap()[&0x1100], [0x1108]);
        assert!(verify(&img, "_root\n_leaf", None).is_ok());
        // With no starts command, the fallback still skips local labels.
        put(&mut data, 16, 2);
        for label in [b"Ltmp0", b"ltmp0"] {
            data[295..300].copy_from_slice(label);
            assert_eq!(parse(&data).unwrap().symbols.len(), 2);
        }
    }

    #[test]
    fn function_size_excludes_branch_shaped_data() {
        let code: Vec<_> = [0xd65f03c0u32, 0x14000001, 0xd65f03c0]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        let img = image(
            vec![(0, "root"), (8, "leaf")],
            BTreeMap::from([(0, 4), (8, 4)]),
            0,
            &code,
            4096,
            true,
            8,
        )
        .unwrap();
        assert!(calls(&img, Path::new("unused")).unwrap().is_empty());
        assert!(verify(&img, "root\nleaf", None).is_err());
    }

    #[test]
    fn only_bounded_alignment_fill_between_functions() {
        for (fill, align, ok) in [
            (0u32, 8, true),
            (0xd503201f, 8, true),
            (0, 4, false),
            (0x12345678, 8, false),
        ] {
            let mut code = [0; 12];
            code[4..8].copy_from_slice(&fill.to_le_bytes());
            let img = image(
                vec![(0, "root"), (8, "leaf")],
                BTreeMap::from([(0, 4), (8, 4)]),
                0,
                &code,
                4096,
                true,
                align,
            )
            .unwrap();
            assert_eq!(verify(&img, "root\nleaf", None).is_ok(), ok);
        }
    }

    #[test]
    fn aliases_share_slots_across_local_definitions() {
        let img = fixture(vec![(0, "f"), (0, "g"), (4, "f"), (8, "h")]);
        for roots in [["f", "g"], ["g", "f"]] {
            let order = expand(&img, &roots, &Calls::new());
            assert_eq!(order, roots);
            assert!(verify(&img, &order.join("\n"), None).is_ok());
        }
        assert!(verify(&img, "g\nh\nf", None).is_err());
    }

    #[test]
    fn method_spellings_and_exact_symbols() {
        let kill = "_RNvMsT_NtCsdnanKjkF2cC_3std7processNtB5_5Child4kill";
        let a = "_ZN3foo3bar17h0123456789abcdefE";
        let b = "_ZN3foo3bar17hfedcba9876543210E";
        let img = fixture(vec![(0, kill), (4, a), (8, b)]);
        for name in ["<std::process::Child>::kill", "std::process::Child::kill"] {
            assert_eq!(resolve(&img, name, true).unwrap(), [kill]);
        }
        assert_eq!(normalize("<Vec<u8>>::len"), "Vec<u8>::len");
        assert_eq!(normalize("<T as Trait>::f"), "<T as Trait>::f");
        assert_eq!(resolve(&img, b, true).unwrap(), [b]);
        assert_eq!(
            resolve(&img, "_ZN3foo3bar17h0000000000000000E", true).unwrap(),
            [a, b]
        );
        assert_eq!(resolve(&img, "foo::bar", true).unwrap(), [a, b]);
    }

    #[test]
    fn generic_characters_are_not_delimiters() {
        for path in [
            "foo::bar::<'>'>",
            "foo::bar::<'<'>",
            r"foo::bar::<'\'', '>'>",
            "foo::bar::<&'a Vec<fn() -> u8>>",
        ] {
            assert_eq!(generic_base(path), Some("foo::bar"), "{path}");
        }
    }

    #[test]
    fn encoded_exports_have_source_aliases() {
        let cb = "app::pruv_node::export_pruv_m_f_2_1_x_11_run_command_c_callback";
        let img = fixture(vec![(0, cb)]);
        for name in [
            "export_run_command",
            "runCommand",
            "export_pruv_m_f_2_1_x_11_run_command",
        ] {
            assert_eq!(
                resolve(&img, &format!("@export {name}"), true).unwrap(),
                [cb]
            );
        }
    }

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
        let code = [0; 0x1400 - 0x940];
        let make = |bytes| {
            image(
                vec![(0x978, "_login"), (0x128c, "_next")],
                BTreeMap::new(),
                0x940,
                bytes,
                16384,
                true,
                4,
            )
            .unwrap()
        };
        let image = make(&code);
        assert!(verify(&image, "_login\n_next", None).is_ok());
        assert!(verify(&image, "_next", None).is_err());
        let mut bad = code;
        bad[0] = 1;
        let image = make(&bad);
        assert!(verify(&image, "_login\n_next", None).is_err());
    }

    #[test]
    fn generic_instances() {
        assert_eq!(generic_base("foo::<u8>::{closure#0}"), None);
        assert_eq!(generic_base("foo::<Vec<u8>>"), Some("foo"));
        let a = "__RINvC3foo3barhE";
        let b = "__RINvC3foo3barjE";
        let image = fixture(vec![(0, b), (12, a)]);
        assert_eq!(resolve(&image, "foo::bar", true).unwrap(), [b, a]);
        assert_eq!(resolve(&image, "foo::bar::<u8>", true).unwrap(), [a]);
    }

    #[test]
    fn wrappers_and_order() {
        let cb =
            "__RNvNtNtCs1A2b3C4d5E6_14filetools_pruv3run9pruv_node29export_run_command_c_callback";
        let compute = "__RNvXs1_NtNtCs1A2b3C4d5E6_14filetools_pruv3run9pruv_nodeINtB5_3JobNCNvB5_18export_run_command0ENtNtCsc9eSospY3pU_4napi4task4Task7computeB9_";
        let resolve_job = compute
            .replace("3Job", "9OutputJob")
            .replace("7compute", "7resolve");
        let image = fixture(vec![
            (0, cb),
            (4, "_other"),
            (8, compute),
            (12, &resolve_job),
        ]);
        for name in ["runCommand", "export_run_command"] {
            let list =
                format!("_other\n@export {name}\nfiletools_pruv::export_run_command_c_callback");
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
        let image = fixture(vec![
            (0, "_a"),
            (4, "_local"),
            (8, "_local"),
            (12, "_b"),
            (12, "_alias"),
        ]);
        let order = "_a\n_local\n_b\n_alias";
        assert!(verify(&image, order, None).is_ok());
        let mut symbols = image.symbols;
        symbols.push((6, "_gap"));
        let image = fixture(symbols);
        assert!(verify(&image, order, None).is_err());
    }

    #[test]
    fn generated_capture_symbols_match_the_launch_profile() {
        use pruv_core::{check, codegen, modules, mono, napi};
        let src = r#"
            pub fn capture(file: str, args: Vec<String>) -> Option<String> ! proc, alloc {
                let names: ProcessArgs = proc_args_push(proc_args_new(), "LC_ALL");
                let values: ProcessArgs = proc_args_push(proc_args_new(), "C");
                match proc_run(file, args, "", names, values, 1000, 200000, true, false) {
                    Ok(text) => { return Some::<String>(move text); }
                    Err(code) => { return None::<String>; }
                }
            }
        "#;
        let mut unit =
            modules::load_source(Path::new("main.pruv"), src).unwrap_or_else(|_| panic!("load"));
        check::check_explicit(&mut unit.prog, unit.g4.as_mut().unwrap(), &[]).unwrap();
        let program = mono::specialize_g4(&unit.prog, unit.g4.as_ref())
            .unwrap()
            .program;
        let asynchronous = HashSet::new();
        let (mut rs, _, uses_proc_run) = codegen::gen_rust_napi_states(
            &program,
            true,
            100,
            "requires",
            &[],
            &asynchronous,
            (&[], &[]),
        )
        .unwrap();
        let glue = napi::node_glue(
            &mut rs,
            &program,
            &napi::Options {
                sync: &Default::default(),
                asynchronous: &asynchronous,
                states: &[],
                sealed: &[],
                owned_output: false,
                external_string: true,
                uses_proc_run,
                fs_reader: false,
            },
            false,
        )
        .unwrap();
        assert!(glue.contains("fn load(poll: bool)"));
        let names = [
            "app::pruv_node::output_alarm::load",
            "app::pruv_node::reactor::wake",
            "app::pruv_node::reactor::timer",
            "app::pruv_node::reactor::Active::drive",
            "app::pruv_impl::pruv_ready_capture",
            "app::pruv_node::PruvExternalString",
            "app::pruv_impl::pruv_g6_proc_args_push",
            "app::pruv_node::export_capture",
        ];
        for name in names {
            for part in name.split("::").skip(1) {
                assert!(
                    ["mod ", "fn ", "struct "].iter().any(|kind| {
                        let decl = format!("{kind}{part}");
                        [&glue, &rs].iter().any(|src| {
                            src.match_indices(&decl)
                                .any(|(i, _)| src[i + decl.len()..].starts_with([' ', '(', '<']))
                        })
                    }),
                    "{name}: missing {part}"
                );
            }
        }
        let mut symbols = vec![(0, "napi_register_module_v1"), (4, "entry")];
        symbols.extend(
            names
                .iter()
                .enumerate()
                .map(|(i, &name)| (8 + i as u64 * 4, name)),
        );
        let image = image(symbols, BTreeMap::new(), 0, &[0; 40], 16, true, 4).unwrap();
        let order = launch_order(&image, vec!["entry"], &Calls::new());
        for name in names {
            assert!(order.contains(&name), "{name}");
        }
    }

    #[test]
    fn nested_module_keys_and_duplicate_locals() {
        for prefix in ["", "Vec<", "&", "[", "(", ";", ",", "foo<(&"] {
            let path = format!("{prefix}app::sub::pruv_node::export_query");
            assert_eq!(export_parts(&path), Some(("app::sub", "query")));
        }
        let init = "napi_register_module_v1";
        let wake = "&app::sub::pruv_node::reactor::wake";
        let export = "[app::sub::pruv_node::export_query";
        let img = fixture(vec![
            (0, init),
            (4, wake),
            (8, export),
            (12, export),
            (16, "app::pruv_node::export_other"),
        ]);
        assert_eq!(
            launch_order(&img, vec![init], &Calls::new()),
            [init, export, wake]
        );
    }

    #[test]
    fn registration_boundaries() {
        for path in [
            "napi_register_module_v1",
            "app::__CTOR_PRIVATE_REF::init",
            "app::pruv_node::output_alarm::load",
            "napi::bindgen_runtime::module_register::register",
        ] {
            assert!(registration(path), "{path}");
        }
        for path in [
            "napi_register_module_v10",
            "app::output_alarm::load_extra",
            "app::register",
            "app::pruv_node::reactor::wake",
        ] {
            assert!(!registration(path), "{path}");
        }
    }

    #[test]
    fn automatic_startup_requires_elf_and_callees_and_non_strict_mode() {
        let init = "napi_register_module_v1";
        let image = fixture(vec![(0, "entry"), (4, init), (8, "leaf")]);
        let calls = Calls::from([(0, vec![8])]);
        for (strict, elf) in [(true, true), (true, false), (false, false)] {
            assert_eq!(
                profile_order(&image, vec!["entry"], Some(&calls), strict, elf),
                ["entry", "leaf"]
            );
        }
        assert_eq!(
            profile_order(&image, vec!["entry"], None, false, true),
            ["entry"]
        );
        assert_eq!(
            profile_order(&image, vec!["entry"], Some(&calls), false, true),
            [init, "entry", "leaf"]
        );
    }

    #[test]
    fn indirect_families_are_unique_and_exports_follow_reactor_scope() {
        let init = "napi_register_module_v1";
        let wake = "demo::pruv_node::reactor::wake";
        let export = "demo::pruv_node::export_query::callback";
        let other = "elsewhere::pruv_node::export_query::callback";
        let promise = "napi::async_work::promise::settle";
        let image = fixture(vec![
            (0, other),
            (4, wake),
            (8, export),
            (12, promise),
            (16, init),
        ]);
        let graph = Calls::from([(4, vec![8, 12])]);
        assert_eq!(
            launch_order(&image, vec![promise, export, init, promise], &graph),
            [init, export, promise, wake]
        );
        assert!(process_runtime("std::sys::process::unix::Command::spawn"));
        assert!(process_runtime(
            "napi::bindgen_runtime::js_values::string::convert"
        ));
        assert!(!process_runtime("demo::unrelated"));
    }

    #[test]
    fn registration_precedes_profile_even_without_a_reactor() {
        let ctor = "other::module::__CTOR_PRIVATE_REF::__ctor_private";
        let init = "napi_register_module_v1";
        let image = fixture(vec![(0, "entry"), (4, ctor), (8, init)]);
        assert_eq!(
            launch_order(&image, vec!["entry", init], &Calls::new()),
            [ctor, init, "entry"]
        );
        let plain = fixture(vec![(0, "entry"), (4, ctor)]);
        assert_eq!(
            launch_order(&plain, vec!["entry"], &Calls::new()),
            ["entry"]
        );
    }

    #[test]
    fn launch_order_inserts_registration_and_expands_callbacks() {
        let register = "app::pruv_node::_napi_rs_internal_register_export_run";
        let spawn = "std::process::Command::spawn";
        let wake = "app::pruv_node::reactor::wake";
        let image = fixture(vec![
            (0, "entry"),
            (4, wake),
            (8, "leaf"),
            (12, spawn),
            (16, register),
            (20, "napi_register_module_v1"),
        ]);
        let graph = Calls::from([(4, vec![8, 12, 0])]);
        assert_eq!(
            launch_order(&image, vec!["entry"], &graph),
            [
                register,
                "napi_register_module_v1",
                spawn,
                "entry",
                wake,
                "leaf"
            ]
        );
        assert!(launch_order(&image, vec![], &graph).is_empty());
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
            BTreeMap::new(),
            0,
            &code,
            16384,
            true,
            4,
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
        assert_eq!(direct_target("bnd jmp 7e3b0"), Some(0x7e3b0));
        assert_eq!(direct_target("data16 addr32 callq 0x99960"), Some(0x99960));
        assert_eq!(direct_target("notrack jmp *%rax"), None);
    }

    #[test]
    fn rejects_other_formats_and_truncation() {
        for data in [b"MZ".as_slice(), b"\x7fELF", b"\xcf\xfa\xed\xfe"] {
            assert!(parse(data).is_err());
        }
    }
}
