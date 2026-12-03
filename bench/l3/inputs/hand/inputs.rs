// LMAP-B hand Rust: three UTF-16 input checks from Lair (commit 657ef63e), written first, as a Rust programmer writes
// the job over UTF-16 code units (`&[u16]`, what a JS string is). root.pruv ports this file with the same structure
// (README.md, structure table).
#![allow(dead_code)]

// ---------------------------------------------------------------- backend/inputs/common.ts `validEffort`
// The JSON layer hands over the field as `Some(units)` when it is a string and `None` otherwise.
pub const EFFORT_MAX: i64 = 40;

pub fn valid_effort(effort: Option<&[u16]>) -> bool {
    match effort {
        Some(e) => e.len() >= 1 && e.len() as i64 <= EFFORT_MAX,
        None => false,
    }
}

// ---------------------------------------------------------------- backend/migrate/memory-split.ts `clip`
// Callers pass a positive cap (SECTION_CAP, TEXT_CAP); `max >= 0` is the precondition.
// The first `max` code units, one shorter when the last kept unit is a high surrogate (no half pair at the end).
fn clip(text: &[u16], max: i64) -> &[u16] {
    if text.len() as i64 <= max {
        return text;
    }
    if max > 0 {
        let last = text[max as usize - 1];
        if last >= 0xD800 && last <= 0xDBFF {
            return &text[..max as usize - 1];
        }
    }
    &text[..max as usize]
}

// Harness driver (`_test`): `clip` returns a prefix of `text`, so its length is the whole answer.
pub fn clip_len_test(text: &[u16], max: i64) -> i64 {
    clip(text, max).len() as i64
}

// ---------------------------------------------------------------- backend/transfer/schema.ts `plainFileName`
// One file name every OS can create: 1..=255 units, none of <>:"|?*\/ or U+0000..U+001F, no '.' or ' ' at the end,
// not a reserved device name (con prn aux nul com1-9 lpt1-9, ASCII case-insensitive, alone or before a '.').
pub const FILE_NAME_MAX: i64 = 255;

fn unsafe_unit(c: u16) -> bool {
    c < 32 || c == 60 || c == 62 || c == 58 || c == 34 || c == 124 || c == 63 || c == 42 || c == 92 || c == 47
}

// `name` starts with the lowercase ASCII `word`, ASCII A-Z folded.
fn starts_folded(name: &[u16], word: &str) -> bool {
    let w = word.as_bytes();
    if name.len() < w.len() {
        return false;
    }
    let mut k = 0;
    while k < w.len() {
        let mut c = name[k];
        if c >= 65 && c <= 90 {
            c += 32;
        }
        if c != w[k] as u16 {
            return false;
        }
        k += 1;
    }
    true
}

fn reserved(name: &[u16]) -> bool {
    let mut end = 0;
    if starts_folded(name, "con") || starts_folded(name, "prn") || starts_folded(name, "aux") || starts_folded(name, "nul") {
        end = 3;
    } else if (starts_folded(name, "com") || starts_folded(name, "lpt")) && name.len() >= 4 && name[3] >= 49 && name[3] <= 57 {
        end = 4;
    } else {
        return false;
    }
    end == name.len() || name[end] == 46
}

pub fn plain_file_name(name: &[u16]) -> bool {
    let n = name.len();
    if n < 1 || n as i64 > FILE_NAME_MAX {
        return false;
    }
    let mut k = 0;
    while k < n {
        if unsafe_unit(name[k]) {
            return false;
        }
        k += 1;
    }
    if name[n - 1] == 46 || name[n - 1] == 32 {
        return false;
    }
    !reserved(name)
}
