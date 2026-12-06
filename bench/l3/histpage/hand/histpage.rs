pub struct Window {
    pub text: String,
    pub from: i64,
    pub total: i64,
}

fn step(byte: u8) -> i64 {
    if byte >= 240 { return 2; }
    if byte < 128 || byte >= 192 { return 1; }
    return 0;
}

pub fn text_units(text: &str) -> i64 {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut count = 0;
    while i < bytes.len() {
        count = count + step(bytes[i]);
        i = i + 1;
    }
    return count;
}

pub fn page_start(text: &str, offset: i64, from: i64, total: i64) -> i64 {
    let mut start = offset;
    if start > total { start = total; }
    if start <= from { return start; }
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut left = start - from;
    while i < bytes.len() && left > 0 {
        let units = step(bytes[i]);
        if units > left { return start - 1; }
        left = left - units;
        i = i + 1;
    }
    return start;
}

pub fn next_offset(end: i64, total: i64) -> i64 {
    if end < total { return end; }
    return -1;
}

pub fn part_code(has_part: bool, part: &str) -> i64 {
    if !has_part { return 1; }
    if part == "task" { return 0; }
    if part == "result" { return 1; }
    if part == "partial" { return 2; }
    if part == "activity" { return 3; }
    return -1;
}

fn trailing_space(text: &str, end: usize) -> usize {
    let bytes = text.as_bytes();
    let z = bytes[end - 1];
    if (9 <= z && z <= 13) || z == 32 { return 1; }
    if end < 2 { return 0; }
    let y = bytes[end - 2];
    if y == 194 && z == 160 { return 2; }
    if end < 3 { return 0; }
    let x = bytes[end - 3];
    if x == 225 && y == 154 && z == 128 { return 3; }
    if x == 226 && y == 128 && ((128 <= z && z <= 138) || z == 168 || z == 169 || z == 175) { return 3; }
    if x == 226 && y == 129 && z == 159 { return 3; }
    if x == 227 && y == 128 && z == 128 { return 3; }
    if x == 239 && y == 187 && z == 191 { return 3; }
    return 0;
}

fn push_int(mut out: String, code: i64) -> String {
    use std::fmt::Write;
    write!(&mut out, "{}", code).unwrap();
    return out;
}

pub fn entry_text(state: &str, kind: &str, target: &str, has_exit: bool, exit_code: i64, tail: &str, truncated: bool) -> String {
    let mut out = String::from(state);
    out.push_str(" ");
    out.push_str(kind);
    out.push_str(" ");
    out.push_str(target);
    if has_exit {
        out.push_str(" (exit ");
        out = push_int(out, exit_code);
        out.push_str(")");
    }
    let bytes = tail.as_bytes();
    let mut end = bytes.len();
    if end > 0 {
        while end > 0 {
            let space = trailing_space(tail, end);
            if space == 0 { break; }
            end = end - space;
        }
        let mut start = 0;
        let mut i = 0;
        out.push_str("\n  ");
        while i < end {
            if bytes[i] == 10 {
                out.push_str(&tail[start..i]);
                out.push_str("\n  ");
                start = i + 1;
            }
            i = i + 1;
        }
        out.push_str(&tail[start..end]);
        if truncated { out.push_str("\n  …(truncated)"); }
    }
    return out;
}

struct Span {
    lo: usize,
    hi: usize,
    narrow: bool,
    units: i64,
}

fn width(byte: u8) -> usize {
    if byte >= 240 { return 4; }
    if byte >= 224 { return 3; }
    if byte >= 192 { return 2; }
    return 1;
}

fn span(text: &str, from: i64, to: i64) -> Span {
    if to <= 0 || from >= 2 * (text.len() as i64) {
        return Span { lo: 0, hi: 0, narrow: false, units: text_units(text) };
    }
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut lo = 0;
    let mut hi = 0;
    let mut narrow = false;
    let mut count = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        let size = width(byte);
        if size > bytes.len() - i { break; }
        let mut units = 1;
        if byte >= 240 { units = 2; }
        let next = count + units;
        if count < from && next > from { narrow = true; }
        if count >= from && next <= to {
            if lo == hi { lo = i; }
            hi = i + size;
        }
        count = next;
        i = i + size;
    }
    return Span { lo: lo, hi: hi, narrow: narrow, units: count };
}

fn add_units(a: i64, b: i64) -> i64 {
    if b > 9223372036854775807 - a { return 9223372036854775807; }
    return a + b;
}

pub fn activity_window(entries: &[String], offset: i64, budget: i64) -> Window {
    let mut want_from = 0;
    if offset > 0 { want_from = offset - 1; }
    let want_to = offset + budget + 2;
    let mut text = String::new();
    let mut from = want_from;
    let mut total = 0;
    let mut i = 0;
    while i < entries.len() {
        if i > 0 {
            if total >= want_from && total < want_to { text.push_str("\n"); }
            total = add_units(total, 1);
        }
        let entry = entries[i].as_str();
        let range = span(entry, want_from - total, want_to - total);
        if range.narrow { from = want_from + 1; }
        if range.lo < range.hi && entry.is_char_boundary(range.lo) && entry.is_char_boundary(range.hi) {
            text.push_str(&entry[range.lo..range.hi]);
        }
        total = add_units(total, range.units);
        i = i + 1;
    }
    if from > total { from = total; }
    return Window { text: text, from: from, total: total };
}

pub fn clip_len(text: &str, chars: i64) -> usize {
    if chars == 0 { return 0; }
    if chars >= text.len() as i64 { return text.len(); }
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut left = chars;
    while i < bytes.len() {
        let units = step(bytes[i]);
        if units > left { return i; }
        left = left - units;
        i = i + 1;
    }
    return i;
}

pub fn queue_kind(has_waiting: bool, prep: bool, children: bool, engine_update: bool, admin: bool) -> i64 {
    if !has_waiting { return 0; }
    if prep { return 1; }
    if children { return 2; }
    if engine_update { return 3; }
    if admin { return 4; }
    return 5;
}

pub fn queue_flags(text: &str, attachments: i64, delivery: bool, mode: bool, held: &str, stuck: &str, waiting_kind: i64) -> i64 {
    let mut flags = waiting_kind * 64;
    if clip_len(text, 200) < text.len() { flags = flags + 1; }
    if attachments > 0 { flags = flags + 2; }
    if delivery { flags = flags + 4; }
    if mode { flags = flags + 8; }
    if held.len() > 0 { flags = flags + 16; }
    if waiting_kind != 0 && stuck.len() > 0 { flags = flags + 32; }
    return flags;
}

pub fn trim_truncated(was: bool, text: &str, chars: i64) -> bool {
    return was || clip_len(text, chars) < text.len();
}
