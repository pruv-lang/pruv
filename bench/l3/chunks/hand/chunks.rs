// LMAP-T hand Rust (written first): document chunks of Lair 657ef63e: `splitText` (documents/chunker.ts:7) and
// `joinRangeParts` (documents/context.ts:103). Both count JS string length in UTF-16 units; the text is UTF-8 here,
// so one loop counts the units of the bytes: a non-continuation byte is one unit, a 4-byte lead (>= 240) one more.
// root.pruv has the same structure: i64 byte bounds `lo..hi` for `rest`, byte loops for `trim()`, `length`,
// `lastIndexOf`, `charCodeAt` and the unit-to-byte cut, one String per kept piece, one per joined text.
#![allow(dead_code)]

// ---------------------------------------------------------------- UTF-16 units of UTF-8 bytes
/// Units a byte adds: 0 for a continuation byte (128..=191), 2 for a 4-byte lead (a surrogate pair), else 1.
fn width(c: i64) -> i64 {
    if c >= 128 && c < 192 {
        return 0;
    }
    if c >= 240 {
        return 2;
    }
    1
}

/// `s.length` (UTF-16 units).
fn units(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut n: i64 = 0;
    let mut k: i64 = 0;
    while k < b.len() as i64 {
        n += width(b[k as usize] as i64);
        k += 1;
    }
    n
}

/// `trim()` white space, ASCII set 9..13 and 32 (KD-1: the TS uses the Unicode set).
fn is_space(c: i64) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

/// The first byte of `s[lo..hi]` after leading white space (`hi` if all white space).
fn trim_start(s: &str, lo: i64, hi: i64) -> i64 {
    let b = s.as_bytes();
    let mut i: i64 = lo;
    while i < hi && is_space(b[i as usize] as i64) {
        i += 1;
    }
    i
}

/// The end of `s[lo..hi]` before trailing white space (`lo` if all white space).
fn trim_end(s: &str, lo: i64, hi: i64) -> i64 {
    let b = s.as_bytes();
    let mut j: i64 = hi;
    while j > lo && is_space(b[(j - 1) as usize] as i64) {
        j -= 1;
    }
    j
}

// ---------------------------------------------------------------- splitText (chunker.ts:7)
/// `rest.length > max` for `rest = s[lo..hi]` (stops at the first unit past `max`).
fn longer_than(s: &str, lo: i64, hi: i64, max: i64) -> bool {
    let b = s.as_bytes();
    let mut u: i64 = 0;
    let mut i: i64 = lo;
    while i < hi {
        u += width(b[i as usize] as i64);
        if u > max {
            return true;
        }
        i += 1;
    }
    false
}

/// `rest.lastIndexOf(ch, max)` for an ASCII `ch` (a unit index, -1 if absent).
fn last_unit_of(s: &str, lo: i64, hi: i64, ch: i64, max: i64) -> i64 {
    let b = s.as_bytes();
    let mut found: i64 = -1;
    let mut u: i64 = 0;
    let mut i: i64 = lo;
    while i < hi && u <= max {
        let c = b[i as usize] as i64;
        if c == ch {
            found = u;
        }
        u += width(c);
        i += 1;
    }
    found
}

/// `rest.charCodeAt(cut - 1)` is a high surrogate (0xD800..0xDBFF): unit `cut - 1` is the first unit of a 4-byte char.
fn high_before(s: &str, lo: i64, hi: i64, cut: i64) -> bool {
    let b = s.as_bytes();
    let mut u: i64 = 0;
    let mut i: i64 = lo;
    while i < hi && u < cut {
        let c = b[i as usize] as i64;
        if c >= 240 && u == cut - 1 {
            return true;
        }
        u += width(c);
        i += 1;
    }
    false
}

/// The byte index of unit `cut` of `s[lo..hi]` (the first char start at or after it; `hi` past the end).
fn byte_at(s: &str, lo: i64, hi: i64, cut: i64) -> i64 {
    let b = s.as_bytes();
    let mut u: i64 = 0;
    let mut i: i64 = lo;
    while i < hi {
        let c = b[i as usize] as i64;
        if (c < 128 || c >= 192) && u >= cut {
            return i;
        }
        u += width(c);
        i += 1;
    }
    i
}

/// `s[a..b]` copied.
fn piece(s: &str, a: i64, b: i64) -> String {
    String::from(&s[a as usize..b as usize])
}

fn split_text(text: &str, max: i64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut lo = trim_start(text, 0, text.len() as i64);
    let mut hi = trim_end(text, lo, text.len() as i64);
    while longer_than(text, lo, hi, max) {
        let mut cut = last_unit_of(text, lo, hi, 10, max);
        if 2 * cut < max {
            cut = last_unit_of(text, lo, hi, 32, max);
        }
        if 2 * cut < max {
            cut = max;
        }
        if high_before(text, lo, hi, cut) {
            cut -= 1;
        }
        // LG-24: never true on valid UTF-8 (see root.pruv); kept so the structure matches.
        if cut < 1 {
            cut = 1;
        }
        let at = byte_at(text, lo, hi, cut);
        let a = trim_start(text, lo, at);
        let b = trim_end(text, a, at);
        if b > a {
            out.push(piece(text, a, b));
        }
        lo = trim_start(text, at, hi);
        hi = trim_end(text, lo, hi);
    }
    if lo < hi {
        out.push(piece(text, lo, hi));
    }
    out
}

// ---------------------------------------------------------------- joinRangeParts (context.ts:103)
fn push_word(out: String, w: &str) -> String {
    if w.len() as i64 > 1099511627776 - out.len() as i64 {
        return out;
    }
    let mut out = out;
    out.push_str(w);
    out
}

pub fn join_range_parts(parts: &Vec<String>) -> String {
    let mut full = String::new();
    let mut k: i64 = 0;
    while k < parts.len() as i64 {
        if k > 0 {
            full = push_word(full, ", ");
        }
        full = push_word(full, &parts[k as usize]);
        k += 1;
    }
    if units(&full) <= 400 {
        return full;
    }
    let mut kept = String::new();
    let mut size: i64 = 0;
    k = 0;
    while k < parts.len() as i64 {
        let part = units(&parts[k as usize]);
        let next = if kept.len() > 0 { size + 2 + part } else { part };
        if next + 3 > 400 {
            break;
        }
        if kept.len() > 0 {
            kept = push_word(kept, ", ");
        }
        kept = push_word(kept, &parts[k as usize]);
        size = next;
        k += 1;
    }
    push_word(kept, ", \u{2026}")
}

// ---------------------------------------------------------------- test driver (same encoding as root.pruv)
/// `ends[0]` = piece count, `ends[1 + k]` = end of piece k in the returned joined text. `len(ends) >= len(words) + 1`.
fn joined(words: &Vec<String>, ends: &mut [i64]) -> String {
    let mut out = String::new();
    ends[0] = words.len() as i64;
    let mut k: i64 = 0;
    while k < words.len() as i64 {
        out = push_word(out, &words[k as usize]);
        ends[(k + 1) as usize] = out.len() as i64;
        k += 1;
    }
    out
}

/// LG-27: `splitText` returns a bare `Vec<String>`. `len(ends) == len(text) + 1`.
pub fn split_text_test(text: &str, max: i64, ends: &mut [i64]) -> String {
    let pieces = split_text(text, max);
    joined(&pieces, ends)
}
