// LMAP-AV hand Rust (written first): Lair b90b6c53 src/backend/agy-stream.ts, the line splitter of `createAgyParser`
// with `MAX_LINE`, `AGY_TOOL_KIND` + `agyActivityKind`, `deniedName` and `deniedNote`, with the `wireExtra.agy` denied
// texts of src/shared/i18n/wire-extra.ts (ko 47-52, en 182-187) as a fixed table. The splitter closure state is two
// params (`buffer`, `overflow`); its result is three per-field entries (LMAPAH-G1). `UiLanguage` is a code (ko 0, en 1),
// a `WorkerActivityKind` its index in WORKER_ACTIVITY_KINDS. Text is UTF-8 (`&str`); JS `.length` / `slice` count
// UTF-16 units and are counted by hand. `trim()` / `toLowerCase()` are ASCII here (KD-1 / KD-2). README.md has the rows.
#![allow(dead_code)]

// ---------------------------------------------------------------- createAgyParser line splitter
// MAX_LINE = 16 * 1024 * 1024 (UTF-16 units)
pub fn max_line() -> i64 {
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
fn utf16_len(s: &str) -> i64 {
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
fn push(buffer: &str, chunk: &str, overflow: bool) -> AgyPush {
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
    if rest.len() as i64 > max_line() && utf16_len(&rest) > max_line() {
        return AgyPush { lines, rest: String::new(), overflow: true };
    }
    AgyPush { lines, rest, overflow: false }
}

pub fn push_lines(buffer: &str, chunk: &str, overflow: bool) -> Vec<String> {
    push(buffer, chunk, overflow).lines
}

pub fn push_rest(buffer: &str, chunk: &str, overflow: bool) -> String {
    push(buffer, chunk, overflow).rest
}

pub fn push_overflow(buffer: &str, chunk: &str, overflow: bool) -> bool {
    push(buffer, chunk, overflow).overflow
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
// WORKER_ACTIVITY_KINDS (src/shared/schedule-lists.ts:14): read 0, search 1, list 2, command 3, web 4, edit 5, other 6
fn agy_tool_kind(name: &str) -> Option<i64> {
    if name == "view_file" {
        return Some(0);
    }
    if name == "list_dir" {
        return Some(2);
    }
    None
}

// AGY_TOOL_KIND[name] ?? 'other', as a lookup of the table's own keys (KD-3: TS also reads the object prototype)
pub fn agy_activity_kind(name: &str) -> i64 {
    match agy_tool_kind(name) {
        Some(k) => k,
        None => 6,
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

// the regex chain of deniedName: write 0, command 1, url 2, read 3, mcp 4, none -1
fn denied_kind(action: &str, display: &str) -> i64 {
    if key_has(action, display, "write") || key_has(action, display, "edit") || key_has(action, display, "create")
        || key_has(action, display, "replace") {
        return 0;
    }
    if key_has(action, display, "command") || key_has(action, display, "shell") || key_has(action, display, "bash")
        || key_has(action, display, "terminal") {
        return 1;
    }
    if key_has(action, display, "read_url") || key_has(action, display, "fetch") || key_has(action, display, "browse") {
        return 2;
    }
    if key_has(action, display, "read") || key_has(action, display, "view") || key_has(action, display, "list")
        || key_has(action, display, "grep") || key_has(action, display, "search") {
        return 3;
    }
    if key_has(action, display, "mcp") {
        return 4;
    }
    -1
}

// wireExtra.agy.denied.* (wire-extra.ts ko 47-51, en 182-186)
fn denied_label(kind: i64, lang: i64) -> String {
    if lang == 1 {
        if kind == 0 {
            return String::from("file write");
        } else if kind == 1 {
            return String::from("command run");
        } else if kind == 2 {
            return String::from("URL read");
        } else if kind == 3 {
            return String::from("file read");
        }
        return String::from("MCP tool");
    }
    if kind == 0 {
        return String::from("파일 쓰기");
    } else if kind == 1 {
        return String::from("명령 실행");
    } else if kind == 2 {
        return String::from("주소 읽기");
    } else if kind == 3 {
        return String::from("파일 읽기");
    }
    String::from("MCP 도구")
}

// s.slice(0, max) in UTF-16 units; a pair across the cut is dropped whole (KD-4: TS keeps its lone high half)
fn cut_units(s: &str, max: i64) -> String {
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

// deniedName(item, language): item is { action, displayName }
pub fn denied_name(action: &str, display: &str, lang: i64) -> String {
    let kind = denied_kind(action, display);
    if kind >= 0 {
        return denied_label(kind, lang);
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

// deniedNote(denied, language): denied[k] is { action: actions[k], displayName: names[k] } (LMAPAM-P1)
pub fn denied_note(actions: &[String], names: &[String], lang: i64) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut out = String::new();
    let mut k = 0;
    while k < actions.len() {
        let name = denied_name(&actions[k], &names[k], lang);
        if !name.is_empty() && !listed(&seen, &name) {
            if !seen.is_empty() {
                out.push_str(", ");
            } else if lang == 1 {
                out.push_str("Actions agy was not allowed to take: ");
            } else {
                out.push_str("agy 가 허용받지 못한 동작: ");
            }
            out.push_str(&name);
            seen.push(name);
        }
        k += 1;
    }
    out
}
