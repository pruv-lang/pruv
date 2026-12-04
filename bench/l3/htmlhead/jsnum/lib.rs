// LMAPAF-G1 trusted extern: JS `Number(text)` (ECMAScript StringToNumber) on a UTF-8 byte span.
// Pruv and its std have no decimal-text-to-f64 form; this crate is the trusted library the port calls through
// `--rust-extern jsnum=...`, and hand Rust calls the same function (pattern of LMAPAB-G1 `rulesha::hash12`).
// Plain std, no registry crate, so it builds with rustc on every lane. Not proved by Pruv.
//
// StringToNumber: trim StrWhiteSpaceChar (TAB VT FF SP NBSP U+FEFF, the other Zs, LF CR U+2028 U+2029);
// empty -> 0; `0x`/`0o`/`0b` digits (no sign) -> exact value rounded to nearest, ties to even;
// [+-]? ( `Infinity` | digits `.` digits? exp? | `.` digits exp? | digits exp? ) -> correctly rounded decimal
// (std `f64::from_str` after the grammar check, so its `inf` / `nan` spellings are not taken); anything else NaN.
// Invalid UTF-8 gives NaN (the port only passes spans of a validated buffer).

fn js_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}'
        | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

fn digits(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    i
}

fn decimal(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let rest = &s[i..];
    if rest == "Infinity" {
        return if b[0] == b'-' { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let int_end = digits(b, i);
    let mut j = int_end;
    let mut frac = 0;
    if j < b.len() && b[j] == b'.' {
        let k = digits(b, j + 1);
        frac = k - j - 1;
        j = k;
    }
    if int_end == i && frac == 0 {
        return f64::NAN;
    }
    if j < b.len() && (b[j] == b'e' || b[j] == b'E') {
        let mut k = j + 1;
        if k < b.len() && (b[k] == b'+' || b[k] == b'-') {
            k += 1;
        }
        let e = digits(b, k);
        if e == k {
            return f64::NAN;
        }
        j = e;
    }
    if j != b.len() {
        return f64::NAN;
    }
    s.parse::<f64>().unwrap_or(f64::NAN)
}

fn radix(b: &[u8], bits: u32) -> f64 {
    if b.is_empty() {
        return f64::NAN;
    }
    let mut v: Vec<bool> = Vec::with_capacity(b.len() * bits as usize);
    for &c in b {
        let d = match c {
            b'0'..=b'9' => (c - b'0') as u32,
            b'a'..=b'f' => (c - b'a' + 10) as u32,
            b'A'..=b'F' => (c - b'A' + 10) as u32,
            _ => return f64::NAN,
        };
        if d >= 1 << bits {
            return f64::NAN;
        }
        for k in (0..bits).rev() {
            v.push(d >> k & 1 == 1);
        }
    }
    let first = match v.iter().position(|&x| x) {
        Some(p) => p,
        None => return 0.0,
    };
    let v = &v[first..];
    if v.len() <= 53 {
        return v.iter().fold(0u64, |m, &x| m << 1 | x as u64) as f64;
    }
    let mut m = v[..53].iter().fold(0u64, |m, &x| m << 1 | x as u64);
    let round = v[53];
    let sticky = v[54..].iter().any(|&x| x);
    if round && (sticky || m & 1 == 1) {
        m += 1;
    }
    let exp = (v.len() - 53) as i32;
    if exp > 1100 {
        return f64::INFINITY;
    }
    m as f64 * 2f64.powi(exp)
}

/// JS `Number(text)` for the UTF-8 bytes `text`.
pub fn number(text: &[u8]) -> f64 {
    let s = match std::str::from_utf8(text) {
        Ok(s) => s.trim_matches(js_space),
        Err(_) => return f64::NAN,
    };
    if s.is_empty() {
        return 0.0;
    }
    let b = s.as_bytes();
    if b.len() > 2 && b[0] == b'0' {
        match b[1] {
            b'x' | b'X' => return radix(&b[2..], 4),
            b'o' | b'O' => return radix(&b[2..], 3),
            b'b' | b'B' => return radix(&b[2..], 1),
            _ => {}
        }
    }
    decimal(s)
}
