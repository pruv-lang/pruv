// LMAP-T hand Rust (written first, re-shaped by LMAP-ADA): document chunks of Lair dc75b4738: `splitText`
// (documents/chunker.ts:7) and `joinRangeParts` (documents/context.ts:103). Both count JS string length in UTF-16
// units; the text is UTF-8 here, so one loop counts the units of the bytes: a non-continuation byte is one unit, a
// 4-byte lead (>= 240) one more. root.pruv has the same structure: usize byte bounds `lo..hi` for `rest`, byte loops
// for `trim()`, `length`, `lastIndexOf`, `charCodeAt` and the unit-to-byte cut, one String per kept piece, one per
// joined text.
#![allow(dead_code)]

// ---------------------------------------------------------------- UTF-16 units of UTF-8 bytes
/// Units a byte adds: 0 for a continuation byte (128..=191), 2 for a 4-byte lead (a surrogate pair), else 1.
fn width(c: u8) -> usize {
    if c >= 128 && c < 192 {
        return 0;
    }
    if c >= 240 {
        return 2;
    }
    1
}

/// `s.length` (UTF-16 units).
fn units(s: &str) -> usize {
    let b = s.as_bytes();
    let mut n: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        n += width(b[k]);
        k += 1;
    }
    n
}

/// `trim()` white space, ASCII set 9..13 and 32 (KD-1: the TS uses the Unicode set).
fn is_space(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

/// The first byte of `s[lo..hi]` after leading white space (`hi` if all white space).
fn trim_start(s: &str, lo: usize, hi: usize) -> usize {
    let b = s.as_bytes();
    let mut i: usize = lo;
    while i < hi && is_space(b[i]) {
        i += 1;
    }
    i
}

/// The end of `s[lo..hi]` before trailing white space (`lo` if all white space).
fn trim_end(s: &str, lo: usize, hi: usize) -> usize {
    let b = s.as_bytes();
    let mut j: usize = hi;
    while j > lo && is_space(b[j - 1]) {
        j -= 1;
    }
    j
}

// ---------------------------------------------------------------- splitText (chunker.ts:7)
/// `rest.length > max` for `rest = s[lo..hi]` (stops at the first unit past `max`).
fn longer_than(s: &str, lo: usize, hi: usize, max: usize) -> bool {
    let b = s.as_bytes();
    let mut u: usize = 0;
    let mut i: usize = lo;
    while i < hi {
        u += width(b[i]);
        if u > max {
            return true;
        }
        i += 1;
    }
    false
}

/// `rest.lastIndexOf(ch, max)` for an ASCII `ch`: a unit index, None if absent.
fn last_unit_of(s: &str, lo: usize, hi: usize, ch: u8, max: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut found: Option<usize> = None;
    let mut u: usize = 0;
    let mut i: usize = lo;
    while i < hi && u <= max {
        let c: u8 = b[i];
        if c == ch {
            found = Some(u);
        }
        u += width(c);
        i += 1;
    }
    found
}

/// A found cut is used only at or past half of `max` (an absent one is below it).
fn cut_of(found: Option<usize>, max: usize) -> Option<usize> {
    match found {
        Some(u) => {
            if 2 * u >= max {
                return Some(u);
            }
            None
        }
        None => None,
    }
}

/// `rest.charCodeAt(cut - 1)` is a high surrogate (0xD800..0xDBFF): unit `cut - 1` is the first unit of a 4-byte char.
fn high_before(s: &str, lo: usize, hi: usize, cut: usize) -> bool {
    let b = s.as_bytes();
    let mut u: usize = 0;
    let mut i: usize = lo;
    while i < hi && u < cut {
        let c: u8 = b[i];
        if c >= 240 && u == cut - 1 {
            return true;
        }
        u += width(c);
        i += 1;
    }
    false
}

/// The byte index of unit `cut` of `s[lo..hi]` (the first char start at or after it; `hi` past the end).
fn byte_at(s: &str, lo: usize, hi: usize, cut: usize) -> usize {
    let b = s.as_bytes();
    let mut u: usize = 0;
    let mut i: usize = lo;
    while i < hi {
        let c: u8 = b[i];
        if (c < 128 || c >= 192) && u >= cut {
            return i;
        }
        u += width(c);
        i += 1;
    }
    i
}

/// `s[a..b]` copied.
fn piece(s: &str, a: usize, b: usize) -> String {
    String::from(&s[a..b])
}

pub fn split_text(text: &str, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let n: usize = text.len();
    let mut lo: usize = trim_start(text, 0, n);
    let mut hi: usize = trim_end(text, lo, n);
    while longer_than(text, lo, hi, max) {
        let mut cut: usize = max;
        match cut_of(last_unit_of(text, lo, hi, 10, max), max) {
            Some(u) => {
                cut = u;
            }
            None => match cut_of(last_unit_of(text, lo, hi, 32, max), max) {
                Some(u) => {
                    cut = u;
                }
                None => {}
            },
        }
        if high_before(text, lo, hi, cut) {
            cut -= 1;
        }
        // LG-24: never true on valid UTF-8 (see root.pruv); kept so the structure matches.
        if cut < 1 {
            cut = 1;
        }
        let at: usize = byte_at(text, lo, hi, cut);
        let a: usize = trim_start(text, lo, at);
        let b: usize = trim_end(text, a, at);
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
// Every push keeps the text within 2^40 bytes (LMAPE-G6: the prover needs the bound at each push).
pub fn join_range_parts(parts: &Vec<String>) -> String {
    let n: usize = parts.len();
    let mut full = String::new();
    let mut k: usize = 0;
    while k < n {
        if k > 0 && full.len() <= 1099511627774 {
            full.push_str(", ");
        }
        let p: &str = &parts[k];
        if p.len() <= 1099511627776 - full.len() {
            full.push_str(p);
        }
        k += 1;
    }
    if units(&full) <= 400 {
        return full;
    }
    let mut kept = String::new();
    let mut size: usize = 0;
    k = 0;
    while k < n {
        let p: &str = &parts[k];
        let part: usize = units(p);
        let mut next: usize = part;
        if kept.len() > 0 {
            next = size + 2 + part;
        }
        if next + 3 > 400 {
            break;
        }
        if kept.len() > 0 && kept.len() <= 1099511627774 {
            kept.push_str(", ");
        }
        if p.len() <= 1099511627776 - kept.len() {
            kept.push_str(p);
        }
        size = next;
        k += 1;
    }
    if kept.len() <= 1099511627771 {
        kept.push_str(", \u{2026}");
    }
    kept
}
