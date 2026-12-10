// LMAP-AV / AAJ hand Rust (written first): Lair dc75b4738 src/backend/agy-stream.ts, the line splitter of
// `createAgyParser` with `MAX_LINE`, `AGY_TOOL_KIND` + `agyActivityKind`, `deniedName` and `deniedNote`, with the
// `wireExtra.agy` denied texts of src/shared/i18n/wire-extra.ts (ko 47-52, en 186-191) as a fixed table. The splitter
// closure state is two params (`buffer`, `overflow`) and its result one `AgyPush`. Text is UTF-8 (`&str`); JS `.length`
// / `slice` count UTF-16 units and are counted by hand. `trim()` / `toLowerCase()` are ASCII here (KD-1 / KD-2).
#![allow(dead_code)]

// ---------------------------------------------------------------- createAgyParser line splitter
// MAX_LINE = 16 * 1024 * 1024 (UTF-16 units)
pub fn max_line() -> usize {
    16 * 1024 * 1024
}

// the ASCII part of the JS `trim()` set (KD-1)
pub fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

fn trim_start(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && is_space(b[i]) {
        i += 1;
    }
    i
}

fn trim_end(s: &str, lo: usize) -> usize {
    let b = s.as_bytes();
    let mut i = b.len();
    while i > lo && is_space(b[i - 1]) {
        i -= 1;
    }
    i
}

// handle(raw): `const line = raw.trim(); if (!line) return;` then the line goes to parseAgyLine
fn push_line(mut lines: Vec<String>, raw: &str) -> Vec<String> {
    let lo = trim_start(raw);
    let hi = trim_end(raw, lo);
    if hi > lo {
        lines.push(raw[lo..hi].to_string());
    }
    lines
}

// `.length`: UTF-16 units, one per char below U+10000 and two above (a lead byte >= 0xF0)
fn utf16_len(s: &str) -> usize {
    let mut units = 0;
    for &c in s.as_bytes() {
        if c >= 240 {
            units += 2;
        } else if c < 128 || c >= 192 {
            units += 1;
        }
    }
    units
}

pub struct AgyPush {
    pub lines: Vec<String>,
    pub rest: String,
    pub overflow: bool,
}

// push(chunk) on the state (buffer, overflow): the lines `handle` passes on, the new buffer, the new overflow. One pass
// over `chunk` (TS re-slices the whole buffer per line); the first line is the old buffer plus the chunk head.
pub fn push(buffer: &str, chunk: &str, overflow: bool) -> AgyPush {
    if overflow {
        return AgyPush { lines: Vec::new(), rest: buffer.to_string(), overflow: true };
    }
    let mut lines = Vec::new();
    let rest;
    match chunk.find('\n') {
        None => {
            let mut s = String::with_capacity(buffer.len() + chunk.len());
            s.push_str(buffer);
            s.push_str(chunk);
            rest = s;
        }
        Some(first) => {
            let mut head = String::with_capacity(buffer.len() + first);
            head.push_str(buffer);
            head.push_str(&chunk[..first]);
            lines = push_line(lines, &head);
            let mut start = first + 1;
            while let Some(k) = chunk[start..].find('\n') {
                lines = push_line(lines, &chunk[start..start + k]);
                start = start + k + 1;
            }
            rest = chunk[start..].to_string();
        }
    }
    // a UTF-16 unit takes at least one UTF-8 byte, so a rest of at most MAX_LINE bytes needs no count
    if rest.len() > max_line() && utf16_len(&rest) > max_line() {
        return AgyPush { lines, rest: String::new(), overflow: true };
    }
    AgyPush { lines, rest, overflow: false }
}

// end(): `if (!overflow) handle(buffer); buffer = '';` -> the line handled, if any
pub fn end_line(buffer: &str, overflow: bool) -> Option<String> {
    if overflow {
        return None;
    }
    let lo = trim_start(buffer);
    let hi = trim_end(buffer, lo);
    if hi > lo {
        return Some(buffer[lo..hi].to_string());
    }
    None
}

// ---------------------------------------------------------------- AGY_TOOL_KIND, agyActivityKind
// WORKER_ACTIVITY_KINDS (src/shared/schedule-lists.ts:19), in its order
pub enum ActivityKind {
    Read,
    Search,
    List,
    Command,
    Web,
    Edit,
    Other,
}

fn agy_tool_kind(name: &str) -> Option<ActivityKind> {
    if name == "view_file" {
        return Some(ActivityKind::Read);
    }
    if name == "list_dir" {
        return Some(ActivityKind::List);
    }
    None
}

// AGY_TOOL_KIND[name] ?? 'other', as a lookup of the table's own keys (KD-3: TS also reads the object prototype)
pub fn agy_activity_kind(name: &str) -> ActivityKind {
    match agy_tool_kind(name) {
        Some(k) => k,
        None => ActivityKind::Other,
    }
}

// ---------------------------------------------------------------- deniedName, deniedNote
// toLowerCase() of one byte, ASCII only (KD-2)
fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 {
        return b + 32;
    }
    b
}

// /w/.test(s.toLowerCase()) for a lowercase ASCII word `w`
fn has_word(s: &str, w: &str) -> bool {
    let (b, p) = (s.as_bytes(), w.as_bytes());
    if p.len() > b.len() {
        return false;
    }
    let mut i = 0;
    while i + p.len() <= b.len() {
        let mut k = 0;
        while k < p.len() && lower(b[i + k]) == p[k] {
            k += 1;
        }
        if k == p.len() {
            return true;
        }
        i += 1;
    }
    false
}

// `${action} ${displayName}` holds `w` (no word has a space, so a hit lies inside one of the two)
fn key_has(action: &str, display: &str, w: &str) -> bool {
    has_word(action, w) || has_word(display, w)
}

#[derive(Clone, Copy)]
pub enum DeniedKind {
    Write,
    Command,
    Url,
    Read,
    Mcp,
}

#[derive(Clone, Copy)]
pub enum UiLanguage {
    Ko,
    En,
}

// the regex chain of deniedName, in its order
fn denied_kind(action: &str, display: &str) -> Option<DeniedKind> {
    if key_has(action, display, "write") || key_has(action, display, "edit") || key_has(action, display, "create")
        || key_has(action, display, "replace") {
        return Some(DeniedKind::Write);
    }
    if key_has(action, display, "command") || key_has(action, display, "shell") || key_has(action, display, "bash")
        || key_has(action, display, "terminal") {
        return Some(DeniedKind::Command);
    }
    if key_has(action, display, "read_url") || key_has(action, display, "fetch") || key_has(action, display, "browse") {
        return Some(DeniedKind::Url);
    }
    if key_has(action, display, "read") || key_has(action, display, "view") || key_has(action, display, "list")
        || key_has(action, display, "grep") || key_has(action, display, "search") {
        return Some(DeniedKind::Read);
    }
    if key_has(action, display, "mcp") {
        return Some(DeniedKind::Mcp);
    }
    None
}

// wireExtra.agy.denied.* (wire-extra.ts ko 47-51, en 186-190)
fn denied_label(kind: DeniedKind, lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::En => match kind {
            DeniedKind::Write => "file write",
            DeniedKind::Command => "command run",
            DeniedKind::Url => "URL read",
            DeniedKind::Read => "file read",
            DeniedKind::Mcp => "MCP tool",
        },
        UiLanguage::Ko => match kind {
            DeniedKind::Write => "파일 쓰기",
            DeniedKind::Command => "명령 실행",
            DeniedKind::Url => "주소 읽기",
            DeniedKind::Read => "파일 읽기",
            DeniedKind::Mcp => "MCP 도구",
        },
    }
}

// s.slice(0, max) in UTF-16 units; a pair across the cut is dropped whole (KD-4: TS keeps its lone high half)
fn cut_units(s: &str, max: usize) -> String {
    let b = s.as_bytes();
    let mut units = 0;
    let mut at = 0;
    while at < b.len() {
        let c = b[at];
        let (mut w, mut u) = (4, 2);
        if c < 128 {
            (w, u) = (1, 1);
        } else if c < 224 {
            (w, u) = (2, 1);
        } else if c < 240 {
            (w, u) = (3, 1);
        }
        if units + u > max || at + w > b.len() {
            break;
        }
        units += u;
        at += w;
    }
    s[..at].to_string()
}

pub struct Denied {
    pub action: String,
    pub display: String,
}

// deniedName(item, language): item is { action, displayName }
pub fn denied_name(action: &str, display: &str, lang: UiLanguage) -> String {
    if let Some(k) = denied_kind(action, display) {
        let t = denied_label(k, lang);
        return t.to_string();
    }
    if !display.is_empty() {
        return cut_units(display, 60);
    }
    cut_units(action, 60)
}

// new Set(...) keeps the first of equal names: a linear scan (parseResult keeps at most 50 denied items)
fn listed(names: &[String], name: &str) -> bool {
    let mut i = 0;
    while i < names.len() {
        if names[i] == name {
            return true;
        }
        i += 1;
    }
    false
}

// deniedNote(denied, language)
pub fn denied_note(denied: &[Denied], lang: UiLanguage) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut out = String::new();
    let mut k = 0;
    while k < denied.len() {
        let d = &denied[k];
        let name = denied_name(&d.action, &d.display, lang);
        if !name.is_empty() && !listed(&seen, &name) {
            if !seen.is_empty() {
                out.push_str(", ");
            } else {
                match lang {
                    UiLanguage::En => out.push_str("Actions agy was not allowed to take: "),
                    UiLanguage::Ko => out.push_str("agy 가 허용받지 못한 동작: "),
                }
            }
            out.push_str(&name);
            seen.push(name);
        }
        k += 1;
    }
    out
}
