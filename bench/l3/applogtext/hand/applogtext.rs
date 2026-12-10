// LMAP-DB hand Rust, re-written by LMAP-YO for Lair dc75b4738 src/backend/app-log.ts (the text part of the app log).
// root.pruv follows it function by function. JS `.length` / `slice` count UTF-16 units; a cut line never splits a
// code point (README KD-1).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogSource { Main, Backend, Speech, Screen, Terminal }

// MAX_LINE = 2000 (UTF-16 units)
pub fn max_line() -> usize {
    2000
}

// LOG_FILES = ['lair.log', 'lair.1.log', 'lair.2.log']
pub fn log_file_count() -> usize {
    3
}

pub fn log_file(i: usize) -> &'static str {
    if i == 0 {
        return "lair.log";
    } else if i == 1 {
        return "lair.1.log";
    }
    "lair.2.log"
}

// LogSource
pub fn source_name(source: LogSource) -> &'static str {
    match source {
        LogSource::Main => "main",
        LogSource::Backend => "backend",
        LogSource::Speech => "speech",
        LogSource::Screen => "screen",
        LogSource::Terminal => "terminal",
    }
}

fn push_source(mut out: String, source: LogSource) -> String {
    match source {
        LogSource::Main => out.push_str("main"),
        LogSource::Backend => out.push_str("backend"),
        LogSource::Speech => out.push_str("speech"),
        LogSource::Screen => out.push_str("screen"),
        LogSource::Terminal => out.push_str("terminal"),
    }
    out
}

pub fn log_directory(data_dir: &str) -> String {
    let d = data_dir.as_bytes();
    let mut out = String::with_capacity(data_dir.len() + 5);
    if d.is_empty() {
        out.push_str("logs");
    } else if d[d.len() - 1] == 47 {
        out.push_str(data_dir);
        out.push_str("logs");
    } else {
        out.push_str(data_dir);
        out.push_str("/logs");
    }
    out
}

// ---------------------------------------------------------------- trimEnd
// bytes of a JS WhiteSpace / LineTerminator code point that ends at `end` (not before `lo`), 0 if none
fn ws_len_before(t: &[u8], lo: usize, end: usize) -> usize {
    if end <= lo {
        return 0;
    }
    let c = t[end - 1];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c < 128 {
        return 0;
    }
    if end - lo >= 2 && t[end - 2] == 0xC2 && c == 0xA0 {
        return 2;
    }
    if end - lo >= 3 {
        let a = t[end - 3];
        let b = t[end - 2];
        if a == 0xE1 && b == 0x9A && c == 0x80 {
            return 3;
        }
        if a == 0xE2 && b == 0x80 && ((c >= 0x80 && c <= 0x8A) || c == 0xA8 || c == 0xA9 || c == 0xAF) {
            return 3;
        }
        if a == 0xE2 && b == 0x81 && c == 0x9F {
            return 3;
        }
        if a == 0xE3 && b == 0x80 && c == 0x80 {
            return 3;
        }
        if a == 0xEF && b == 0xBB && c == 0xBF {
            return 3;
        }
    }
    0
}

fn trim_end_at(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut i = hi;
    loop {
        let w = ws_len_before(t, lo, i);
        if w == 0 {
            break;
        }
        i -= w;
    }
    i
}

// `.length`: UTF-16 units, one per char below U+10000 and two above (a lead byte >= 0xF0)
// `.length`: UTF-16 units, one per char below U+10000 and two above (a lead byte >= 0xF0)
fn units(t: &str) -> usize {
    let bytes = t.as_bytes();
    let mut n: usize = 0;
    let mut k: usize = 0;
    while k < bytes.len() {
        let c = bytes[k];
        if c >= 240 {
            n += 2;
        } else if c < 128 || c >= 192 {
            n += 1;
        }
        k += 1;
    }
    n
}

fn find_nl(t: &[u8], lo: usize) -> usize {
    match t[lo..].iter().position(|&b| b == 10) {
        Some(k) => lo + k,
        None => t.len(),
    }
}

// `line.length > MAX_LINE ? `${line.slice(0, MAX_LINE)}…` : line` on t[lo..hi]; the cut is a code point boundary (KD-1)

fn push_cut(mut out: String, text: &str, lo: usize, hi: usize) -> String {
    let t = text.as_bytes();
    // a UTF-16 unit takes at least one UTF-8 byte, so a line of at most MAX_LINE bytes needs no count
    if hi - lo <= max_line() {
        out.push_str(&text[lo..hi]);
        return out;
    }
    let mut n: usize = 0;
    let mut i = lo;
    while i < hi {
        let c = t[i];
        if c >= 240 {
            if n + 2 > max_line() {
                break;
            }
            n += 2;
        } else if c < 128 || c >= 192 {
            if n + 1 > max_line() {
                break;
            }
            n += 1;
        }
        i += 1;
    }
    out.push_str(&text[lo..i]);
    if i < hi {
        out.push_str("…");
    }
    out
}

// ---------------------------------------------------------------- logLine
// text.split(/\r?\n/).map(trimEnd).filter(Boolean) -> `${at} [${source}] ${cut}\n` joined; '' = nothing to write.
// Splitting on '\n' alone is the same: trimEnd drops the '\r' before it.
pub fn log_body(source: LogSource, at: &str, text: &str) -> String {
    let t = text.as_bytes();
    let mut out = String::new();
    let mut start = 0;
    loop {
        let k = find_nl(t, start);
        let hi = trim_end_at(t, start, k);
        if hi > start {
            out.push_str(at);
            out.push_str(" [");
            out = push_source(out, source);
            out.push_str("] ");
            out = push_cut(out, text, start, hi);
            out.push_str("\n");
        }
        if k == t.len() {
            break;
        }
        start = k + 1;
    }
    out
}

// `echo?.(lines.join('\n') + '\n')` over the same cut lines; None when no line is left
pub fn echo_text(text: &str) -> Option<String> {
    let t = text.as_bytes();
    let mut out = String::new();
    let mut start: usize = 0;
    while start <= t.len() {
        let k = find_nl(t, start);
        let hi = trim_end_at(t, start, k);
        if hi > start {
            out = push_cut(out, text, start, hi);
            out.push('\n');
        }
        if k == t.len() {
            break;
        }
        start = k + 1;
    }
    if out.is_empty() {
        return None;
    }
    Some(out)
}

// `${at} [main] 로그 ${dropped}줄을 쓰지 못했어.\n`
pub fn dropped_notice(at: &str, dropped: u64) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(at.len() + 64);
    out.push_str(at);
    out.push_str(" [main] 로그 ");
    let _ = write!(out, "{dropped}");
    out.push_str("줄을 쓰지 못했어.\n");
    out
}

pub struct Step {
    pub lines: Vec<String>,
    pub rest: String,
    pub oversized: bool,
}

// `line.length <= MAX_LINE`: a UTF-16 unit takes at least one UTF-8 byte, so a short text needs no count
fn fits(t: &str) -> bool {
    t.len() <= max_line() || units(t) <= max_line()
}

// the bytes of t[..hi] a line keeps: `replace(/\r$/, '')` off the backend, all of them on it
fn line_end(t: &str, hi: usize, backend: bool) -> usize {
    if !backend && hi > 0 && t.as_bytes()[hi - 1] == 13 {
        return hi - 1;
    }
    hi
}

// one more line: t without the bytes line_end drops
fn push_trimmed(mut lines: Vec<String>, t: &str, backend: bool) -> Vec<String> {
    let e = line_end(t, t.len(), backend);
    lines.push(t[..e].to_string());
    lines
}

// the first part is the old rest plus the chunk up to its first '\n'
fn first_part(rest: &str, chunk: &str, first: usize, backend: bool) -> String {
    let mut head = String::with_capacity(rest.len() + first);
    if first > 0 {
        let e = line_end(chunk, first, backend);
        head.push_str(rest);
        head.push_str(&chunk[..e]);
    } else {
        let e = line_end(rest, rest.len(), backend);
        head.push_str(&rest[..e]);
    }
    head
}

// consume(): `(rest + text).split('\n')`, the last piece the new rest (a part when ending). On the backend a rest over
// MAX_LINE units is dropped up to the next line end and over-long parts are not flushed; elsewhere such a rest goes
// out as a line and each part loses one trailing '\r'.
fn consume(source: LogSource, rest: &str, oversized: bool, text: &str, ending: bool) -> Step {
    let backend = match source { LogSource::Backend => true, _ => false };
    let mut over = oversized;
    let mut lines: Vec<String> = Vec::new();
    let mut next = String::new();
    let t = text.as_bytes();
    let first = find_nl(t, 0);
    if first == t.len() {
        next = String::with_capacity(rest.len() + text.len());
        next.push_str(rest);
        next.push_str(text);
    } else {
        if backend && over {
            over = false;
        } else {
            let head = first_part(rest, text, first, backend);
            if !backend || fits(&head) {
                lines.push(head);
            }
        }
        let mut start = first + 1;
        let mut k = find_nl(t, start);
        while k < t.len() {
            if !backend || fits(&text[start..k]) {
                lines = push_trimmed(lines, &text[start..k], backend);
            }
            start = k + 1;
            k = find_nl(t, start);
        }
        next.push_str(&text[start..]);
    }
    if ending {
        if backend && over {
            over = false;
        } else if !backend || fits(&next) {
            if line_end(&next, next.len(), backend) == next.len() {
                lines.push(next);
            } else {
                lines = push_trimmed(lines, &next, backend);
            }
        }
        return Step { lines, rest: String::new(), oversized: false };
    }
    if backend {
        if !fits(&next) {
            over = true;
        }
        if over {
            next = String::new();
        }
    } else if !fits(&next) {
        if line_end(&next, next.len(), backend) == next.len() {
            lines.push(next);
        } else {
            lines = push_trimmed(lines, &next, backend);
        }
        next = String::new();
    }
    Step { lines, rest: next, oversized: over }
}

// write(chunk) on the state (rest, oversized)
pub fn stream_write(source: LogSource, rest: &str, oversized: bool, chunk: &str) -> Step {
    consume(source, rest, oversized, chunk, false)
}

// end(): the same filter with the rest as the last part, then `oversized = false`
pub fn stream_end(source: LogSource, rest: &str, oversized: bool) -> Step {
    consume(source, rest, oversized, "", true)
}

pub fn tail_lines(text: &str, cut: bool) -> Vec<String> {
    let t = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    loop {
        let k = find_nl(t, start);
        if !(cut && start == 0) {
            let hi = trim_end_at(t, start, k);
            if hi > start {
                out.push(text[start..hi].to_string());
            }
        }
        if k == t.len() {
            break;
        }
        start = k + 1;
    }
    out
}

fn copy_line(t: &str) -> String {
    t.to_string()
}

// `const need = count - lines.length; if (need > 0) lines.unshift(...fileLines.slice(-need))`, built once in order
// `const need = count - lines.length; if (need > 0) lines.unshift(...fileLines.slice(-need))`, built once in order.
// `count` can be negative; it is turned into the number of file lines to take once.
pub fn tail_merge(newer: &[String], file_lines: &[String], count: i64) -> Vec<String> {
    let total = file_lines.len();
    let mut need: usize = 0;
    if count > newer.len() as i64 {
        need = (count - newer.len() as i64) as usize;
    }
    let mut from = total;
    if need >= total {
        if need > 0 {
            from = 0;
        }
    } else {
        from = total - need;
    }
    let mut out: Vec<String> = Vec::new();
    out.reserve(total - from + newer.len());
    let mut i = from;
    while i < total {
        out.push(copy_line(&file_lines[i]));
        i += 1;
    }
    let mut j: usize = 0;
    while j < newer.len() {
        out.push(copy_line(&newer[j]));
        j += 1;
    }
    out
}
