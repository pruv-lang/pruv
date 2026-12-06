pub fn ai_window() -> i64 {
    24_000
}

pub fn has_nul_head(bytes: &[u8]) -> bool {
    let mut i = 0;
    while i < bytes.len() && i < 8000 {
        if bytes[i] == 0 {
            return true;
        }
        i += 1;
    }
    false
}

pub fn mixed_endings(text: &str) -> bool {
    let bytes = text.as_bytes();
    let (mut crlf, mut lf) = (false, false);
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            if i + 1 == bytes.len() || bytes[i + 1] != b'\n' {
                return true;
            }
            crlf = true;
        }
        if bytes[i] == b'\n' && (i == 0 || bytes[i - 1] != b'\r') {
            lf = true;
        }
        if lf && crlf {
            return true;
        }
        i += 1;
    }
    false
}

pub fn normalize_eol(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            out.push_str(&text[start..i]);
            out.push_str("\n");
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    out.push_str(&text[start..]);
    out
}

fn width(byte: u8) -> i64 {
    if byte >= 240 {
        return 2;
    }
    if byte >= 128 && byte < 192 {
        return 0;
    }
    1
}

fn units(text: &str, start: usize, end: usize) -> i64 {
    let bytes = text.as_bytes();
    let mut total = 0;
    let mut i = start;
    while i < end {
        total += width(bytes[i]);
        i += 1;
    }
    total
}

pub fn page_stop(text: &str, byte_offset: i64, offset: i64) -> i64 {
    let bytes = text.as_bytes();
    let limit = offset + ai_window();
    let mut stop = offset;
    let mut i = byte_offset as usize;
    while i < bytes.len() {
        let next = stop + width(bytes[i]);
        if next > limit {
            return stop;
        }
        stop = next;
        i += 1;
    }
    stop
}

pub fn next_offset(end: i64, total: i64) -> Option<i64> {
    if end < total {
        return Some(end);
    }
    None
}

#[derive(Default)]
pub struct Replacement {
    pub changed: bool,
    pub from: i64,
    pub to: i64,
    pub insert_start: i64,
    pub insert_end: i64,
    pub old_byte_from: i64,
    pub old_byte_to: i64,
    pub next_byte_from: i64,
    pub next_byte_to: i64,
}

fn same_high(old: &str, next: &str, at: usize) -> bool {
    let a = old.as_bytes();
    let b = next.as_bytes();
    at + 2 < a.len() && at + 2 < b.len() && a[at] >= 240 &&
        a[at] == b[at] && a[at + 1] == b[at + 1] && a[at + 2] / 16 == b[at + 2] / 16
}

pub fn replacement(old: &str, next: &str) -> Replacement {
    let a = old.as_bytes();
    let b = next.as_bytes();
    let mut prefix = 0;
    while prefix < a.len() && prefix < b.len() && a[prefix] == b[prefix] {
        prefix += 1;
    }
    if prefix == a.len() && prefix == b.len() {
        return Replacement::default();
    }
    while !old.is_char_boundary(prefix) || !next.is_char_boundary(prefix) {
        prefix -= 1;
    }

    let mut a_end = a.len();
    let mut b_end = b.len();
    while a_end > prefix && b_end > prefix && a[a_end - 1] == b[b_end - 1] {
        a_end -= 1;
        b_end -= 1;
    }
    // A shared high surrogate consumed one unit of the original suffix budget.
    // When the suffix reaches the prefix, move into that scalar before rounding.
    if (a_end == prefix || b_end == prefix) && same_high(old, next, prefix) {
        a_end += 1;
        b_end += 1;
    }
    // A shared low surrogate cannot survive the scalar-boundary adjustment.
    while !old.is_char_boundary(a_end) || !next.is_char_boundary(b_end) {
        a_end += 1;
        b_end += 1;
    }
    let from = units(old, 0, prefix);
    Replacement {
        changed: true,
        from,
        to: from + units(old, prefix, a_end),
        insert_start: from,
        insert_end: from + units(next, prefix, b_end),
        old_byte_from: prefix as i64,
        old_byte_to: a_end as i64,
        next_byte_from: prefix as i64,
        next_byte_to: b_end as i64,
    }
}
