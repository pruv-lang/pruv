// LMAP-R hand Rust (written first; the Pruv port in ../root.pruv copies this shape). Lair 657ef63e:
//   backend/migrate/other-tool-memory.ts  sectionOf (162, LINE_BREAK 26)
//   shared/common-memory.ts               normalizeMemoryText (16)
//   backend/plan-files.ts                 lastPlanBlock (43)
//   desktop/update/registrations.ts       execToken (23)
// Every regex is a byte loop. Whitespace is the ASCII part of JS `\s` / `trim()` (09-0D, 20); `normalize_memory_text`
// adds U+2028 / U+2029, which are its line breaks. Unicode whitespace and Unicode case are known differences (README).
#![allow(dead_code)]

/// ASCII whitespace of JS `\s` and `String.prototype.trim`: TAB LF VT FF CR SPACE.
pub fn is_ws(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

/// First index in a..b whose byte is not whitespace (b if none).
fn trim_start(s: &[u8], a: usize, b: usize) -> usize {
    let mut i = a;
    while i < b && is_ws(s[i]) {
        i += 1;
    }
    i
}

/// End of s[a..b] without trailing whitespace (a if all whitespace).
fn trim_end(s: &[u8], a: usize, b: usize) -> usize {
    let mut j = b;
    while j > a && is_ws(s[j - 1]) {
        j -= 1;
    }
    j
}

/// Bytes p and q are equal with ASCII A-Z folded to a-z.
fn same_byte(p: u8, q: u8) -> bool {
    p == q || (p >= 65 && p <= 90 && q == p + 32) || (q >= 65 && q <= 90 && p == q + 32)
}

/// x[a..b] equals y[c..d] with ASCII A-Z folded (in place; TS lowers both sides into new strings).
fn same_folded(x: &[u8], a: usize, b: usize, y: &[u8], c: usize, d: usize) -> bool {
    if b - a != d - c {
        return false;
    }
    let mut k = 0;
    while k < b - a {
        if !same_byte(x[a + k], y[c + k]) {
            return false;
        }
        k += 1;
    }
    true
}

// ------------------------------------------------------------------ other-tool-memory.ts sectionOf
/// Body of the level-2 section titled `title` (trimmed, case-folded) up to the next heading of level <= 2, lines joined
/// with "\n". Lines split at "\r\n", "\r", "\n". None when there is no such section.
pub fn section_of(text: &str, title: &str) -> Option<String> {
    let s = text.as_bytes();
    let t = title.as_bytes();
    let n = s.len();
    let wa = trim_start(t, 0, t.len());
    let wb = trim_end(t, wa, t.len());
    let mut inside = false;
    let mut out = String::new();
    let mut lines = 0;
    let mut a = 0;
    loop {
        let mut b = a;
        while b < n && s[b] != 13 && s[b] != 10 {
            b += 1;
        }
        let ta = trim_start(s, a, b);
        let tb = trim_end(s, ta, b);
        let mut level = 0;
        while ta + level < tb && s[ta + level] == 35 {
            level += 1;
        }
        let mut heading_skip = false;
        if level > 0 && level <= 6 && ta + level < tb && (s[ta + level] == 32 || s[ta + level] == 9) {
            let na = trim_start(s, ta + level, tb);
            let mut nb = trim_end(s, na, tb);
            while nb > na && s[nb - 1] == 35 {
                nb -= 1;
            }
            let ma = trim_start(s, na, nb);
            let mb = trim_end(s, ma, nb);
            if inside && level <= 2 {
                break;
            }
            if !inside && level == 2 && same_folded(s, ma, mb, t, wa, wb) {
                inside = true;
                heading_skip = true;
            }
        }
        if inside && !heading_skip {
            if lines > 0 {
                out.push('\n');
            }
            out.push_str(&text[a..b]);
            lines += 1;
        }
        if b == n {
            break;
        }
        a = if s[b] == 13 && b + 1 < n && s[b + 1] == 10 { b + 2 } else { b + 1 };
    }
    if inside { Some(out) } else { None }
}

// ------------------------------------------------------------------ common-memory.ts normalizeMemoryText
/// Width of the whitespace char at i (1 for ASCII, 3 for U+2028 / U+2029), 0 if not whitespace.
fn ws_width(s: &[u8], i: usize) -> usize {
    if is_ws(s[i]) {
        return 1;
    }
    if s[i] == 0xE2 && i + 2 < s.len() && s[i + 1] == 0x80 && (s[i + 2] == 0xA8 || s[i + 2] == 0xA9) {
        return 3;
    }
    0
}

/// CR, LF, or the lead byte of U+2028 / U+2029 (called only where ws_width > 0).
fn is_break(s: &[u8], i: usize) -> bool {
    s[i] == 13 || s[i] == 10 || s[i] == 0xE2
}

/// Width of the control char at i (1 for U+0000-U+001F and U+007F, 2 for U+0080-U+009F), 0 if not a control.
fn control_width(s: &[u8], i: usize) -> usize {
    if s[i] < 32 || s[i] == 127 {
        return 1;
    }
    if s[i] == 0xC2 && i + 1 < s.len() && s[i + 1] >= 0x80 && s[i + 1] <= 0x9F {
        return 2;
    }
    0
}

/// Pass 1, /\s*[\r\n\u2028\u2029]+\s*/g -> ' ': a whitespace run holding a line break becomes one space.
fn join_breaks(text: &str) -> String {
    let s = text.as_bytes();
    let n = s.len();
    let mut out = String::with_capacity(n);
    let mut start = 0;
    let mut i = 0;
    while i < n {
        if ws_width(s, i) == 0 {
            i += 1;
            continue;
        }
        let mut j = i;
        let mut brk = false;
        while j < n && ws_width(s, j) > 0 {
            if is_break(s, j) {
                brk = true;
            }
            j += ws_width(s, j);
        }
        if brk {
            out.push_str(&text[start..i]);
            out.push(' ');
            start = j;
        }
        i = j;
    }
    out.push_str(&text[start..n]);
    out
}

/// Pass 2, /[\u0000-\u001f\u007f-\u009f]/g -> '': controls removed.
fn drop_controls(text: &str) -> String {
    let s = text.as_bytes();
    let n = s.len();
    let mut out = String::with_capacity(n);
    let mut start = 0;
    let mut i = 0;
    while i < n {
        let w = control_width(s, i);
        if w > 0 {
            out.push_str(&text[start..i]);
            start = i + w;
            i += w;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[start..n]);
    out
}

/// join_breaks, then drop_controls, then trim; empty -> None.
pub fn normalize_memory_text(text: &str) -> Option<String> {
    let joined = join_breaks(text);
    let clean = drop_controls(&joined);
    let c = clean.as_bytes();
    let lo = trim_start(c, 0, c.len());
    let hi = trim_end(c, lo, c.len());
    if lo == hi {
        return None;
    }
    let mut o = String::with_capacity(hi - lo);
    o.push_str(&clean[lo..hi]);
    Some(o)
}

// ------------------------------------------------------------------ plan-files.ts lastPlanBlock
/// The trimmed body of the last <plan>...</plan> block whose trimmed body is not empty (lazy, non-overlapping).
pub fn last_plan_block(reply: &str) -> Option<String> {
    let s = reply.as_bytes();
    let n = s.len();
    let mut found = false;
    let mut flo = 0;
    let mut fhi = 0;
    let mut i = 0;
    while i + 6 <= n {
        if &s[i..i + 6] != b"<plan>" {
            i += 1;
            continue;
        }
        let mut k = i + 6;
        while k + 7 <= n && &s[k..k + 7] != b"</plan>" {
            k += 1;
        }
        if k + 7 > n {
            break;
        }
        let lo = trim_start(s, i + 6, k);
        let hi = trim_end(s, lo, k);
        if lo < hi {
            found = true;
            flo = lo;
            fhi = hi;
        }
        i = k + 7;
    }
    if !found {
        return None;
    }
    let mut o = String::with_capacity(fhi - flo);
    o.push_str(&reply[flo..fhi]);
    Some(o)
}

// ------------------------------------------------------------------ registrations.ts execToken
/// " ` $ \ % CR LF: not allowed even inside double quotes.
pub fn exec_bad(c: u8) -> bool {
    c == 34 || c == 96 || c == 36 || c == 92 || c == 37 || c == 13 || c == 10
}

/// Whitespace or ' < > ~ | & ; * ? # ( ): reserved, so the token is quoted.
pub fn exec_reserved(c: u8) -> bool {
    is_ws(c) || c == 39 || c == 60 || c == 62 || c == 126 || c == 124 || c == 38 || c == 59 || c == 42 || c == 63
        || c == 35 || c == 40 || c == 41
}

/// The .desktop Exec program token: None if the path has a byte not allowed in quotes, quoted if it has a reserved one.
pub fn exec_token(path: &str) -> Option<String> {
    let s = path.as_bytes();
    let mut quote = false;
    let mut i = 0;
    while i < s.len() {
        if exec_bad(s[i]) {
            return None;
        }
        if exec_reserved(s[i]) {
            quote = true;
        }
        i += 1;
    }
    if !quote {
        return Some(String::from(path));
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    out.push_str(path);
    out.push('"');
    Some(out)
}
