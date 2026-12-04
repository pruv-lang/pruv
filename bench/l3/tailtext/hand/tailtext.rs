// LMAP-CX hand Rust: Lair a5814a70 src/backend/engine-import/tail.ts `oneLine` (l132), `validThread` (l137) and
// `clipBytes` (l142). `str` (l110) is the host's `typeof value === 'string'`. Bytes of a UTF-8 `&str`, no
// `encode_utf16`, no `char::is_whitespace` (it differs from JS `\s`: U+0085 yes, U+FEFF no); JS `\s` is the table fn
// `space_at`. Each fn has its twin in ../root.pruv in the same order.

// Units a byte adds (copied unchanged from bench/l3/chunks `width`): 0 for a continuation byte (128..=191), 2 for a
// 4-byte lead (a surrogate pair), else 1.
fn width(c: u8) -> i64 {
    if c >= 128 && c < 192 {
        return 0;
    }
    if c >= 240 {
        return 2;
    }
    1
}

// JS `\s` at byte `i`: the byte length of the char there if it is one of TAB, LF, VT, FF, CR, SP, U+00A0, U+1680,
// U+2000..=U+200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF, else 0.
fn space_at(s: &[u8], i: usize) -> usize {
    let n = s.len();
    let c = s[i];
    if c < 128 {
        if c == 32 || (c >= 9 && c <= 13) {
            return 1;
        }
        return 0;
    }
    if c == 0xC2 {
        if i + 1 < n && s[i + 1] == 0xA0 {
            return 2;
        }
        return 0;
    }
    if i + 2 >= n {
        return 0;
    }
    let d = s[i + 1];
    let e = s[i + 2];
    if c == 0xE2 {
        if d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF) {
            return 3;
        }
        if d == 0x81 && e == 0x9F {
            return 3;
        }
        return 0;
    }
    if (c == 0xE1 && d == 0x9A && e == 0x80) || (c == 0xE3 && d == 0x80 && e == 0x80) || (c == 0xEF && d == 0xBB && e == 0xBF) {
        return 3;
    }
    0
}

// oneLine(text, max): `text.replace(/\s+/g, ' ').trim().slice(0, max)` in one pass. A non-space run is pushed as one
// borrowed copy, a gap between runs as one ' ' (only once a later run starts: so no leading or trailing space), and
// the pass stops at the first char that would pass `max` UTF-16 units (a 4-byte char that would split stops before
// it: KD-1).
pub fn one_line(text: &str, max: i64) -> String {
    let b = text.as_bytes();
    let n = b.len();
    let mut out = String::new();
    let mut units: i64 = 0;
    let mut gap = false;
    let mut run = false;
    let mut end: usize = n;
    let mut a: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c = b[i];
        if c >= 128 && c < 192 {
            i += 1;
        } else {
            let w = space_at(b, i);
            if w > 0 {
                if run {
                    out.push_str(&text[a..i]);
                    run = false;
                    gap = true;
                }
                i += w;
            } else if gap && units >= max {
                end = i;
                i = n;
            } else {
                if gap {
                    out.push(' ');
                    units += 1;
                    gap = false;
                }
                let u = width(c);
                if units + u > max {
                    end = i;
                    i = n;
                } else {
                    if !run {
                        a = i;
                        run = true;
                    }
                    units += u;
                    i += 1;
                }
            }
        }
    }
    if run {
        out.push_str(&text[a..end]);
    }
    out
}

// The thread id length cap of `{0,127}` after the first char.
fn thread_max() -> usize {
    128
}

// `[A-Za-z0-9]`
fn is_alnum(c: u8) -> bool {
    (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122)
}

// `[A-Za-z0-9_-]`
fn is_thread_byte(c: u8) -> bool {
    is_alnum(c) || c == 95 || c == 45
}

// validThread(thread): `/^[A-Za-z0-9][A-Za-z0-9_-]{0,127}$/` as a byte loop (all accepted text is ASCII, so bytes
// are UTF-16 units).
pub fn valid_thread(thread: &str) -> bool {
    let b = thread.as_bytes();
    let n = b.len();
    if n < 1 || n > thread_max() {
        return false;
    }
    if !is_alnum(b[0]) {
        return false;
    }
    let mut k = 1;
    while k < n {
        if !is_thread_byte(b[k]) {
            return false;
        }
        k += 1;
    }
    true
}

// clipBytes(text, max): the text when it fits; else the longest prefix of at most `max` bytes that ends on a char
// boundary, then trailing U+FFFD (EF BF BD) stripped (also real ones already at the cut end, as the TS does), one copy.
pub fn clip_bytes(text: &str, max: i64) -> String {
    let b = text.as_bytes();
    if b.len() as i64 <= max {
        return text.to_string();
    }
    let mut e = max as usize;
    while e > 0 && b[e] >= 128 && b[e] < 192 {
        e -= 1;
    }
    while e >= 3 && b[e - 3] == 0xEF && b[e - 2] == 0xBF && b[e - 1] == 0xBD {
        e -= 3;
    }
    text[..e].to_string()
}
