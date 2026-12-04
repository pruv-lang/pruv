// LMAP-AD hand Rust: transfer names and text cuts from Lair (commit 657ef63e), written first, as a Rust programmer
// writes the job. root.pruv ports this file with the same structure (README.md, structure table).
// Text that the TS reads as UTF-16 positions (`alignOffset`, `clipChars`, `utf8ByteLength`) is `&[u16]`, what a JS
// string is. Names and titles are `&str` (valid Unicode; README "Boundary decoding"); `cut_title` counts UTF-16 units
// while it walks the characters, as `plain.length` does.
#![allow(dead_code)]

// ---------------------------------------------------------------- backend/transfer/folder.ts `entryPathValid`
// A package entry path: not empty, no NUL, no empty / "." / ".." piece between '/' (a leading '/' is an empty piece).
pub fn entry_path_valid(path: &str) -> bool {
    let b = path.as_bytes();
    let n = b.len();
    if n == 0 {
        return false;
    }
    let mut start = 0;
    let mut k = 0;
    while k <= n {
        if k == n || b[k] == b'/' {
            let len = k - start;
            if len == 0 || (len == 1 && b[start] == b'.') || (len == 2 && b[start] == b'.' && b[start + 1] == b'.') {
                return false;
            }
            start = k + 1;
        } else if b[k] == 0 {
            return false;
        }
        k += 1;
    }
    true
}

// ---------------------------------------------------------------- backend/transfer/folder.ts `linkInside`
// A link target stays inside the sent folder: walk its pieces from `dir` (relative to the folder). Only the depth of
// the TS stack matters, so it is a counter. Absolute targets, NUL and an empty target are out.
pub fn link_inside(dir: &str, target: &str, windows: bool) -> bool {
    let t = target.as_bytes();
    let n = t.len();
    if n == 0 || t[0] == b'/' {
        return false;
    }
    if windows {
        if t[0] == b'\\' {
            return false;
        }
        if n >= 2 && t[1] == b':' && ((t[0] >= b'A' && t[0] <= b'Z') || (t[0] >= b'a' && t[0] <= b'z')) {
            return false;
        }
    }
    let mut k = 0;
    while k < n {
        if t[k] == 0 {
            return false;
        }
        k += 1;
    }
    // dir.split('/').length pieces, none for "".
    let d = dir.as_bytes();
    let mut depth: i64 = 0;
    if !d.is_empty() {
        depth = 1;
        let mut j = 0;
        while j < d.len() {
            if d[j] == b'/' {
                depth += 1;
            }
            j += 1;
        }
    }
    let mut start = 0;
    k = 0;
    while k <= n {
        if k == n || t[k] == b'/' {
            let len = k - start;
            if len == 2 && t[start] == b'.' && t[start + 1] == b'.' {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
            } else if len != 0 && !(len == 1 && t[start] == b'.') {
                depth += 1;
            }
            start = k + 1;
        }
        k += 1;
    }
    true
}

// ---------------------------------------------------------------- backend/transfer/folder.ts `RESERVED`, `badWindowsName`
// /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i on the whole piece. Non-unicode `i` folds ASCII letters only.
fn lower(c: u8) -> u8 {
    if c >= b'A' && c <= b'Z' { c + 32 } else { c }
}

pub fn reserved(word: &[u8]) -> bool {
    if word.len() == 3 {
        let (a, b, c) = (lower(word[0]), lower(word[1]), lower(word[2]));
        return (a == b'c' && b == b'o' && c == b'n') || (a == b'p' && b == b'r' && c == b'n')
            || (a == b'a' && b == b'u' && c == b'x') || (a == b'n' && b == b'u' && c == b'l');
    }
    if word.len() == 4 {
        let (a, b, c) = (lower(word[0]), lower(word[1]), lower(word[2]));
        return ((a == b'c' && b == b'o' && c == b'm') || (a == b'l' && b == b'p' && c == b't')) && word[3] >= b'1' && word[3] <= b'9';
    }
    false
}

// A name Windows cannot create: <>:"|?*\ or U+0000..U+001F anywhere, '.' or ' ' at the end, or a device name before
// the first '.'. Every test is on ASCII, so the UTF-8 bytes are read directly.
pub fn bad_windows_name(part: &str) -> bool {
    let b = part.as_bytes();
    let n = b.len();
    let mut dot = n; // end of part.split('.')[0]
    let mut k = 0;
    while k < n {
        let c = b[k];
        if c < 32 || c == b'<' || c == b'>' || c == b':' || c == b'"' || c == b'|' || c == b'?' || c == b'*' || c == b'\\' {
            return true;
        }
        if c == b'.' && dot == n {
            dot = k;
        }
        k += 1;
    }
    if n > 0 && (b[n - 1] == b'.' || b[n - 1] == b' ') {
        return true;
    }
    reserved(&b[..dot])
}

// ---------------------------------------------------------------- backend/transfer/folder.ts `safeRootName`
// The platform argument is a code (LMAPK-N2: no enum parameter on a host entry).
pub const PLATFORM_WIN32: i64 = 1;

// / \ NUL always become '_'; on win32 also <>:"|?* and U+0001..U+001F, then '.' and ' ' are cut from the end.
pub fn safe_root_name(name: &str, platform: i64) -> String {
    let win = platform == PLATFORM_WIN32;
    let mut out = String::with_capacity(name.len());
    let mut keep = 0; // byte end after the last char that is not '.' or ' '
    for c in name.chars() {
        let v = c as u32;
        let bad = v == 47 || v == 92 || v == 0
            || (win && (v < 32 || v == 60 || v == 62 || v == 58 || v == 34 || v == 124 || v == 63 || v == 42));
        if bad {
            out.push('_');
        } else {
            out.push(c);
        }
        if bad || (v != 46 && v != 32) {
            keep = out.len();
        }
    }
    if win {
        out.truncate(keep);
    }
    let b = out.as_bytes();
    if b.is_empty() || (b.len() == 1 && b[0] == b'.') || (b.len() == 2 && b[0] == b'.' && b[1] == b'.') {
        return String::from("folder");
    }
    out
}

// ---------------------------------------------------------------- JS `\s` / `trim()` white space
// WhiteSpace + LineTerminator of ECMAScript: TAB LF VT FF CR SP NBSP U+1680 U+2000..U+200A LS PS U+202F U+205F U+3000
// ZWNBSP. (Rust `char::is_whitespace` differs: it has U+0085 and lacks U+FEFF.)
pub fn js_space(c: u32) -> bool {
    c == 32 || (c >= 9 && c <= 13) || c == 0xA0 || c == 0x1680 || (c >= 0x2000 && c <= 0x200A) || c == 0x2028
        || c == 0x2029 || c == 0x202F || c == 0x205F || c == 0x3000 || c == 0xFEFF
}

// ---------------------------------------------------------------- backend/transfer/folder.ts `safeComputerName`
pub const COMPUTER_NAME_MAX: i64 = 64;

fn dropped(v: u32) -> bool {
    v < 32 || v == 0x7F || v == 47 || v == 92 || v == 60 || v == 62 || v == 58 || v == 34 || v == 124 || v == 63 || v == 42
}

// Drop / \ <>:"|?* and controls, fold dot runs to one dot, trim, keep 64 code points, trim the end; nothing but dots
// left gives "computer". One pass: leading white space is never pushed, the first 64 pushed code points are the
// slice, and `keep` cuts the trailing white space of that slice.
pub fn safe_computer_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut count: i64 = 0;
    let mut keep = 0;
    let mut last: u32 = 0; // last pushed char (0: none)
    for c in name.chars() {
        let v = c as u32;
        if dropped(v) || (v == 46 && last == 46) {
            continue;
        }
        let space = js_space(v);
        if space && count == 0 {
            continue;
        }
        if count == COMPUTER_NAME_MAX {
            break;
        }
        out.push(c);
        count += 1;
        last = v;
        if !space {
            keep = out.len();
        }
    }
    out.truncate(keep);
    // /^\.*$/: dot runs are folded, so that is "" or ".".
    let b = out.as_bytes();
    if b.is_empty() || (b.len() == 1 && b[0] == b'.') {
        return String::from("computer");
    }
    out
}

// ---------------------------------------------------------------- backend/requests/common.ts `cutTitle`
pub const TITLE_MAX: i64 = 48;

// White space runs become one space with none at the ends (`plain`, its UTF-16 length `units`). Over `max` units: cut
// at the last space at unit index <= max when that is past max/2, else at `max` units (one less when a surrogate pair
// straddles it), then drop a trailing space. Callers pass max >= 0 (the default 48).
pub fn cut_title(text: &str, max: i64) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut units: i64 = 0;
    let mut pending = false;
    for c in text.chars() {
        if js_space(c as u32) {
            pending = true;
            continue;
        }
        if pending && !plain.is_empty() {
            plain.push(' ');
            units += 1;
        }
        pending = false;
        plain.push(c);
        units += if c as u32 >= 0x10000 { 2 } else { 1 };
    }
    if units <= max {
        return plain;
    }
    // One walk over `plain`: the last space at unit index <= max, and the byte offset of the first char that does not
    // fit in `max` units (`fit`, a char start).
    let mut at: i64 = 0;
    let mut space: i64 = -1;
    let mut space_byte = 0;
    let mut fit = 0;
    let mut byte = 0;
    for c in plain.chars() {
        if at > max {
            break;
        }
        let v = c as u32;
        fit = byte;
        if v == 32 {
            space = at;
            space_byte = byte;
        }
        at += if v >= 0x10000 { 2 } else { 1 };
        byte += c.len_utf8();
    }
    if at <= max {
        fit = byte;
    }
    if 2 * space > max {
        plain.truncate(space_byte);
        return plain;
    }
    if fit > 0 && plain.as_bytes()[fit - 1] == b' ' {
        fit -= 1;
    }
    plain.truncate(fit);
    plain
}

// ---------------------------------------------------------------- backend/requests/ai-result.ts `alignOffset`, `clipChars`
fn high(u: u16) -> bool {
    u >= 0xD800 && u <= 0xDBFF
}

fn low(u: u16) -> bool {
    u >= 0xDC00 && u <= 0xDFFF
}

// An offset at the low half of a pair moves back one unit.
pub fn align_offset(text: &[u16], offset: i64) -> i64 {
    if offset > 0 && offset < text.len() as i64 && low(text[offset as usize]) && high(text[offset as usize - 1]) {
        return offset - 1;
    }
    offset
}

// The first `chars` units, one fewer when the last kept unit is a high surrogate. Callers pass chars >= 0.
fn clip_chars(text: &[u16], chars: i64) -> &[u16] {
    if text.len() as i64 <= chars {
        return text;
    }
    if chars > 0 && high(text[chars as usize - 1]) {
        return &text[..chars as usize - 1];
    }
    &text[..chars as usize]
}

// Harness driver (`_test`): `clip_chars` returns a prefix of `text`, so its length is the whole answer.
pub fn clip_chars_len_test(text: &[u16], chars: i64) -> i64 {
    clip_chars(text, chars).len() as i64
}

// ---------------------------------------------------------------- documents/sheets.ts `colLetters`, `csvName`
// 1 -> A, 26 -> Z, 27 -> AA; col <= 0 -> "". `Math.floor((n - 1) / 26)` with n >= 1 is integer division.
pub fn col_letters(col: i64) -> String {
    let mut out = String::new();
    let mut n = col;
    while n > 0 {
        out.insert(0, (65 + (n - 1) % 26) as u8 as char);
        n = (n - 1) / 26;
    }
    out
}

// The last piece after '/' or '\', without its last extension (a '.' followed by at least one byte); "" gives "표".
pub fn csv_name(name: &str) -> String {
    let b = name.as_bytes();
    let n = b.len();
    let mut start = 0;
    let mut k = 0;
    while k < n {
        if b[k] == b'/' || b[k] == b'\\' {
            start = k + 1;
        }
        k += 1;
    }
    let mut end = n;
    let mut j = n;
    while j > start {
        j -= 1;
        if b[j] == b'.' {
            if j + 1 < n {
                end = j;
            }
            break;
        }
    }
    if end == start {
        return String::from("표");
    }
    String::from(&name[start..end])
}

// ---------------------------------------------------------------- remote/phone-contract.ts `utf8ByteLength`
// A pair is 4 bytes, a lone surrogate 3.
pub fn utf8_byte_length(text: &[u16]) -> i64 {
    let n = text.len();
    let mut bytes: i64 = 0;
    let mut k = 0;
    while k < n {
        let c = text[k];
        if c < 0x80 {
            bytes += 1;
        } else if c < 0x800 {
            bytes += 2;
        } else if high(c) && k + 1 < n && low(text[k + 1]) {
            bytes += 4;
            k += 1;
        } else {
            bytes += 3;
        }
        k += 1;
    }
    bytes
}
