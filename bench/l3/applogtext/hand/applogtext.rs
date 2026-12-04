// LMAP-DB hand Rust (written first): Lair 0db0d8f2 src/backend/app-log.ts, the text part of the app log. `LOG_FILES`
// (12) and `MAX_LINE` (14) are table fns, `logDirectory` (26) a posix join, `logLine` (75) the body text and the dropped
// notice, `logStream` (100) the line splitter as per-field entries (lines, rest, end), `readEnd` (130) the text lines
// and `readLogTail` (151) the newest-first merge. The host keeps the stamp, redaction, files, decoder, keep filter and
// the dropped counter. `LogSource` is a code (main 0, backend 1, speech 2, screen 3, terminal 4). Text is UTF-8 (`&str`);
// JS `.length` / `slice` count UTF-16 units and are counted by hand, `trimEnd` is the exact JS white space set. A cut
// line never splits a code point (KD-1). README.md has the structure table and the known differences.
#![allow(dead_code)]

// ---------------------------------------------------------------- tables
// MAX_LINE = 2000 (UTF-16 units)
pub fn max_line() -> i64 {
    2000
}

// LOG_FILES = ['lair.log', 'lair.1.log', 'lair.2.log']
pub fn log_file_count() -> i64 {
    3
}

pub fn log_file(i: i64) -> &'static str {
    if i == 0 {
        "lair.log"
    } else if i == 1 {
        "lair.1.log"
    } else if i == 2 {
        "lair.2.log"
    } else {
        ""
    }
}

// LogSource
pub fn source_name(code: i64) -> &'static str {
    if code == 0 {
        "main"
    } else if code == 1 {
        "backend"
    } else if code == 2 {
        "speech"
    } else if code == 3 {
        "screen"
    } else {
        "terminal"
    }
}

fn push_source(mut out: String, code: i64) -> String {
    if code == 0 {
        out.push_str("main");
    } else if code == 1 {
        out.push_str("backend");
    } else if code == 2 {
        out.push_str("speech");
    } else if code == 3 {
        out.push_str("screen");
    } else {
        out.push_str("terminal");
    }
    out
}

// ---------------------------------------------------------------- logDirectory
// join(dataDirectory, 'logs') for a normalized posix directory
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
fn units(t: &str) -> i64 {
    let mut n = 0;
    for &c in t.as_bytes() {
        if c >= 240 {
            n += 2;
        } else if c < 128 || c >= 192 {
            n += 1;
        }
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
    if (hi - lo) as i64 <= max_line() {
        out.push_str(&text[lo..hi]);
        return out;
    }
    let mut n: i64 = 0;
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
pub fn log_body(source: i64, at: &str, text: &str) -> String {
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

// `${at} [main] 로그 ${dropped}줄을 쓰지 못했어.\n`
pub fn dropped_notice(at: &str, dropped: i64) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(at.len() + 64);
    out.push_str(at);
    out.push_str(" [main] 로그 ");
    let _ = write!(out, "{}", dropped);
    out.push_str("줄을 쓰지 못했어.\n");
    out
}

// ---------------------------------------------------------------- logStream
pub struct StreamPush {
    lines: Vec<String>,
    rest: String,
}

// write(chunk) on the state `rest`: `(rest + chunk).split(/\r?\n/)`, the last piece the new rest, a rest over MAX_LINE
// units a line. Two pieces scanned once (no concat of the whole text); the first line is the old rest plus the chunk head.
fn stream(rest: &str, chunk: &str) -> StreamPush {
    let c = chunk.as_bytes();
    let mut lines = Vec::new();
    let mut next;
    let first = find_nl(c, 0);
    if first == c.len() {
        next = String::with_capacity(rest.len() + chunk.len());
        next.push_str(rest);
        next.push_str(chunk);
    } else {
        let mut head = String::with_capacity(rest.len() + first);
        if first > 0 {
            head.push_str(rest);
            if c[first - 1] == 13 {
                head.push_str(&chunk[..first - 1]);
            } else {
                head.push_str(&chunk[..first]);
            }
        } else if rest.as_bytes().last() == Some(&13) {
            head.push_str(&rest[..rest.len() - 1]);
        } else {
            head.push_str(rest);
        }
        lines.push(head);
        let mut start = first + 1;
        let mut k = find_nl(c, start);
        while k < c.len() {
            if k > start && c[k - 1] == 13 {
                lines.push(chunk[start..k - 1].to_string());
            } else {
                lines.push(chunk[start..k].to_string());
            }
            start = k + 1;
            k = find_nl(c, start);
        }
        next = chunk[start..].to_string();
    }
    // a UTF-16 unit takes at least one UTF-8 byte, so a rest of at most MAX_LINE bytes needs no count
    if next.len() as i64 > max_line() && units(&next) > max_line() {
        lines.push(next);
        return StreamPush { lines, rest: String::new() };
    }
    StreamPush { lines, rest: next }
}

pub fn stream_lines(rest: &str, chunk: &str) -> Vec<String> {
    let p = stream(rest, chunk);
    p.lines
}

pub fn stream_rest(rest: &str, chunk: &str) -> String {
    let p = stream(rest, chunk);
    p.rest
}

// end(): `const last = rest + decoder.end(); if (last) flush([last])` -> the line flushed, if any
pub fn stream_end(rest: &str) -> Option<String> {
    if rest.is_empty() {
        return None;
    }
    Some(rest.to_string())
}

// ---------------------------------------------------------------- readEnd, readLogTail
// text.split('\n'), shift() when the read started inside the file, map(trimEnd).filter(Boolean)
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
pub fn tail_merge(newer: &[String], file_lines: &[String], count: i64) -> Vec<String> {
    let need = count - newer.len() as i64;
    let mut from = file_lines.len();
    if need > 0 {
        if need >= file_lines.len() as i64 {
            from = 0;
        } else {
            from = file_lines.len() - need as usize;
        }
    }
    let mut out = Vec::with_capacity(file_lines.len() - from + newer.len());
    let mut i = from;
    while i < file_lines.len() {
        out.push(copy_line(&file_lines[i]));
        i += 1;
    }
    let mut j = 0;
    while j < newer.len() {
        out.push(copy_line(&newer[j]));
        j += 1;
    }
    out
}
