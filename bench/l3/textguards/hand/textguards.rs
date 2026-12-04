// LMAP-AN hand Rust: Lair 657ef63e text guards, written before the Pruv port (README.md has the piece table).
// - sentenceBefore (src/backend/evidence.ts): text is the JS string as UTF-16 units (`&[u16]`, LMAP-X), so `start`,
//   `start - 600` and `slice(-300)` are the TS unit offsets. The citation regex is a loop; `\s` and `trim()` use the JS
//   white space set (`js_space`). The result is decoded from the units; a lone surrogate becomes U+FFFD, which is also
//   what the UTF-8 encoding of the JS string gives.
// - tomlString, stripUnsafeText, sessionTitleProblem, redactPasswordQuery, decodeConfigText, encodeConfigText,
//   base64urlEncode take a `&str` and walk its UTF-8 bytes. Every character they test is ASCII or a fixed multi-byte
//   sequence, so byte matching is exact; runs of kept bytes are copied with `push_str`.
#![allow(dead_code)]

// ---------------------------------------------------------------- shared: JS white space
// JS `\s` (no `u` flag) and `String.prototype.trim` on one UTF-16 unit: WhiteSpace and LineTerminator.
pub fn js_space(u: i64) -> bool {
    (9..=13).contains(&u) || u == 32 || u == 160 || u == 5760 || (8192..=8202).contains(&u) || u == 8232 || u == 8233
        || u == 8239 || u == 8287 || u == 12288 || u == 65279
}

// The same set on UTF-8 bytes: the byte length of the white space character that starts at `i`, or 0.
fn space_at(s: &[u8], i: usize) -> usize {
    let n = s.len();
    let c = s[i];
    if (9..=13).contains(&c) || c == 32 {
        return 1;
    }
    if c == 0xC2 && i + 1 < n && s[i + 1] == 0xA0 {
        return 2;
    }
    if i + 2 < n {
        let (d, e) = (s[i + 1], s[i + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && (e <= 0x8A || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return 3;
        }
    }
    0
}

// The byte length of the white space character that ends at `e`, or 0.
fn space_before(s: &[u8], e: usize) -> usize {
    if e >= 1 && space_at(s, e - 1) == 1 {
        return 1;
    }
    if e >= 2 && space_at(s, e - 2) == 2 {
        return 2;
    }
    if e >= 3 && space_at(s, e - 3) == 3 {
        return 3;
    }
    0
}

// ---------------------------------------------------------------- sentenceBefore (backend/evidence.ts)
fn digit_end(t: &[u16], from: usize) -> usize {
    let mut k = from;
    while k < t.len() && (48..=57).contains(&t[k]) {
        k += 1;
    }
    k
}

fn skip_space(t: &[u16], from: usize) -> usize {
    let mut k = from;
    while k < t.len() && js_space(t[k] as i64) {
        k += 1;
    }
    k
}

// `S\d{1,6}-\d{1,6}` at `at`: its end, or -1. A run of 7+ digits never matches (no shorter run is followed by `-` or a
// non-digit).
fn pair_end(t: &[u16], at: usize) -> i64 {
    let n = t.len();
    if at >= n || t[at] != 83 {
        return -1;
    }
    let d = digit_end(t, at + 1);
    if d - (at + 1) < 1 || d - (at + 1) > 6 || d >= n || t[d] != 45 {
        return -1;
    }
    let e = digit_end(t, d + 1);
    if e - (d + 1) < 1 || e - (d + 1) > 6 {
        return -1;
    }
    e as i64
}

// `\[\s*S\d{1,6}-\d{1,6}(?:\s*,\s*S\d{1,6}-\d{1,6})*\s*\]` at `p` (t[p] is `[`): its end, or -1.
fn group_end(t: &[u16], p: usize) -> i64 {
    let n = t.len();
    let mut j = pair_end(t, skip_space(t, p + 1));
    if j < 0 {
        return -1;
    }
    let mut k = skip_space(t, j as usize);
    while k < n && t[k] == 44 {
        j = pair_end(t, skip_space(t, k + 1));
        if j < 0 {
            return -1;
        }
        k = skip_space(t, j as usize);
    }
    if k < n && t[k] == 93 { k as i64 + 1 } else { -1 }
}

// `.!?。` (the strip set besides `\s`); `\n` is also a sentence cut.
fn stop(u: u16) -> bool {
    u == 46 || u == 33 || u == 63 || u == 12290
}

// Units h[lo..hi] as text; a lone surrogate becomes U+FFFD.
fn push_units(mut out: String, h: &[u16], lo: usize, hi: usize) -> String {
    let mut i = lo;
    while i < hi {
        let u = h[i] as u32;
        let mut c = u;
        if (0xD800..=0xDBFF).contains(&u) && i + 1 < hi {
            let w = h[i + 1] as u32;
            if (0xDC00..=0xDFFF).contains(&w) {
                c = 0x10000 + ((u - 0xD800) << 10) + (w - 0xDC00);
                i += 1;
            }
        }
        if (0xD800..=0xDFFF).contains(&c) {
            c = 0xFFFD;
        }
        out.push(char::from_u32(c).unwrap());
        i += 1;
    }
    out
}

// `head` is `text.slice(max(0, start - 600), start)`.
fn sentence_in(head: &[u16]) -> String {
    let m = head.len();
    // .replace(GROUP, ' ')
    let mut h = vec![0u16; m];
    let mut k = 0;
    let mut i = 0;
    while i < m {
        let mut e = -1;
        if head[i] == 91 {
            e = group_end(head, i);
        }
        if e >= 0 {
            h[k] = 32;
            i = e as usize;
        } else {
            h[k] = head[i];
            i += 1;
        }
        k += 1;
    }
    // .replace(/[\s.!?。]+$/, '')
    let mut end = k;
    while end > 0 && (js_space(h[end - 1] as i64) || stop(h[end - 1])) {
        end -= 1;
    }
    // the last of `.!?。\n`
    let mut lo = end;
    while lo > 0 && !(stop(h[lo - 1]) || h[lo - 1] == 10) {
        lo -= 1;
    }
    // .trim().slice(-300)
    while lo < end && js_space(h[lo] as i64) {
        lo += 1;
    }
    while end > lo && js_space(h[end - 1] as i64) {
        end -= 1;
    }
    if end - lo > 300 {
        lo = end - 300;
    }
    push_units(String::with_capacity(3 * (end - lo)), &h, lo, end)
}

pub fn sentence_before(text: &[u16], start: i64) -> String {
    let n = text.len() as i64;
    let mut b = start;
    if b > n {
        b = n;
    }
    let mut a = start - 600;
    if a < 0 {
        a = 0;
    }
    if a > b {
        a = b;
    }
    sentence_in(&text[a as usize..b as usize])
}

// ---------------------------------------------------------------- tomlString (backend/skills-off.ts)
fn hex_digit(d: u8) -> char {
    (if d < 10 { 48 + d } else { 87 + d }) as char
}

pub fn toml_string(value: &str) -> String {
    let s = value.as_bytes();
    let n = s.len();
    let mut out = String::with_capacity(n + 2);
    out.push('"');
    let mut run = 0;
    let mut i = 0;
    while i < n {
        let c = s[i];
        if c == 92 || c == 34 || c < 32 || c == 127 {
            out.push_str(&value[run..i]);
            if c == 92 {
                out.push_str("\\\\");
            } else if c == 34 {
                out.push_str("\\\"");
            } else if c == 10 {
                out.push_str("\\n");
            } else if c == 13 {
                out.push_str("\\r");
            } else if c == 9 {
                out.push_str("\\t");
            } else {
                out.push_str("\\u00");
                out.push(hex_digit(c >> 4));
                out.push(hex_digit(c & 15));
            }
            run = i + 1;
        }
        i += 1;
    }
    out.push_str(&value[run..n]);
    out.push('"');
    out
}

// ---------------------------------------------------------------- stripUnsafeText (logic/lair-link.ts)
// UNSAFE_TEXT at `i`: C0 but tab, line feed and carriage return; DEL and C1 (U+007F-009F); U+061C; U+200E-200F;
// U+202A-202E; U+2066-2069. The byte length of the character, or 0.
fn unsafe_at(s: &[u8], i: usize) -> usize {
    let n = s.len();
    let c = s[i];
    if (c < 32 && c != 9 && c != 10 && c != 13) || c == 127 {
        return 1;
    }
    if i + 1 < n && ((c == 0xC2 && (0x80..=0x9F).contains(&s[i + 1])) || (c == 0xD8 && s[i + 1] == 0x9C)) {
        return 2;
    }
    if i + 2 < n && c == 0xE2 {
        let (d, e) = (s[i + 1], s[i + 2]);
        if (d == 0x80 && (e == 0x8E || e == 0x8F || (0xAA..=0xAE).contains(&e))) || (d == 0x81 && (0xA6..=0xA9).contains(&e)) {
            return 3;
        }
    }
    0
}

pub fn strip_unsafe_text(text: &str) -> String {
    let s = text.as_bytes();
    let n = s.len();
    let mut out = String::with_capacity(n);
    let mut run = 0;
    let mut i = 0;
    while i < n {
        let w = unsafe_at(s, i);
        if w > 0 {
            out.push_str(&text[run..i]);
            i += w;
            run = i;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[run..n]);
    out
}

// ---------------------------------------------------------------- base64 (web/util.ts, logic/lair-link.ts)
// The base64url alphabet: A-Z a-z 0-9 - _.
fn b64_char(v: u32) -> char {
    (if v < 26 { 65 + v } else if v < 52 { 71 + v } else if v < 62 { v - 4 } else if v == 62 { 45 } else { 95 }) as u8 as char
}

// `btoa(binary of the UTF-8 bytes).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')`.
pub fn base64url_encode(text: &str) -> String {
    let s = text.as_bytes();
    let n = s.len();
    let mut out = String::with_capacity((4 * n + 2) / 3);
    let mut i = 0;
    while i + 3 <= n {
        let x = (s[i] as u32) << 16 | (s[i + 1] as u32) << 8 | s[i + 2] as u32;
        out.push(b64_char(x >> 18));
        out.push(b64_char((x >> 12) & 63));
        out.push(b64_char((x >> 6) & 63));
        out.push(b64_char(x & 63));
        i += 3;
    }
    if n - i == 1 {
        let x = (s[i] as u32) << 16;
        out.push(b64_char(x >> 18));
        out.push(b64_char((x >> 12) & 63));
    } else if n - i == 2 {
        let x = (s[i] as u32) << 16 | (s[i + 1] as u32) << 8;
        out.push(b64_char(x >> 18));
        out.push(b64_char((x >> 12) & 63));
        out.push(b64_char((x >> 6) & 63));
    }
    out
}

// encodeConfigText is the same code as base64urlEncode.
pub fn encode_config_text(text: &str) -> String {
    base64url_encode(text)
}

// The 6-bit value of a body character after the replaces (` ` and `-` are `+`, `_` is `/`), or -1.
fn sextet(c: u8) -> i64 {
    if (65..=90).contains(&c) {
        return c as i64 - 65;
    }
    if (97..=122).contains(&c) {
        return c as i64 - 71;
    }
    if (48..=57).contains(&c) {
        return c as i64 + 4;
    }
    if c == 43 || c == 32 || c == 45 {
        return 62;
    }
    if c == 47 || c == 95 {
        return 63;
    }
    -1
}

// TextDecoder('utf-8', { fatal: true }) on the bytes after the BOM: the text, or None on invalid UTF-8.
fn text_of(b: &[u8]) -> Option<String> {
    match std::str::from_utf8(b) {
        Ok(t) => Some(t.to_owned()),
        Err(_) => None,
    }
}

// base64 or base64url (a `+` turned into a space included) to UTF-8 text; null when anything is wrong. atob ignores
// the unused low bits of the last character; TextDecoder (fatal) drops one leading BOM.
pub fn decode_config_text(text: &str) -> Option<String> {
    let s = text.as_bytes();
    let mut n = s.len();
    while n > 0 && s[n - 1] == 61 {
        n -= 1;
    }
    let mut k = 0;
    while k < n {
        if sextet(s[k]) < 0 {
            return None;
        }
        k += 1;
    }
    if n % 4 == 1 {
        return None;
    }
    let m = n / 4 * 3 + if n % 4 == 0 { 0 } else { n % 4 - 1 };
    let mut buf = vec![0u8; m];
    let mut i = 0;
    let mut o = 0;
    while i + 4 <= n {
        let x = (sextet(s[i]) << 18) | (sextet(s[i + 1]) << 12) | (sextet(s[i + 2]) << 6) | sextet(s[i + 3]);
        buf[o] = ((x >> 16) & 255) as u8;
        buf[o + 1] = ((x >> 8) & 255) as u8;
        buf[o + 2] = (x & 255) as u8;
        i += 4;
        o += 3;
    }
    if n - i >= 2 {
        let x = (sextet(s[i]) << 18) | (sextet(s[i + 1]) << 12);
        buf[o] = ((x >> 16) & 255) as u8;
        if n - i == 3 {
            buf[o + 1] = (((x | (sextet(s[i + 2]) << 6)) >> 8) & 255) as u8;
        }
    }
    let mut from = 0;
    if m >= 3 && buf[0] == 0xEF && buf[1] == 0xBB && buf[2] == 0xBF {
        from = 3;
    }
    text_of(&buf[from..])
}

// ---------------------------------------------------------------- sessionTitleProblem (backend/inputs/sessions.ts)
pub const SESSION_TITLE_MAX: usize = 80;

// CONTROL_CHARS (backend/inputs/common.ts): U+0000-001F, U+007F-009F, U+2028, U+2029.
fn has_control(s: &[u8]) -> bool {
    let n = s.len();
    let mut i = 0;
    while i < n {
        let c = s[i];
        if c < 32 || c == 127 {
            return true;
        }
        if c == 0xC2 && i + 1 < n && (0x80..=0x9F).contains(&s[i + 1]) {
            return true;
        }
        if c == 0xE2 && i + 2 < n && s[i + 1] == 0x80 && (s[i + 2] == 0xA8 || s[i + 2] == 0xA9) {
            return true;
        }
        i += 1;
    }
    false
}

pub fn session_title_problem(title: &str) -> bool {
    let s = title.as_bytes();
    if has_control(s) {
        return true;
    }
    // trim()
    let mut lo = 0;
    while lo < s.len() {
        let w = space_at(s, lo);
        if w == 0 {
            break;
        }
        lo += w;
    }
    let mut hi = s.len();
    while hi > lo {
        let w = space_before(s, hi);
        if w == 0 || hi - w < lo {
            break;
        }
        hi -= w;
    }
    // .length in UTF-16 units: one per character, two for a 4-byte one
    let mut units = 0;
    let mut k = lo;
    while k < hi {
        if s[k] < 0x80 || s[k] >= 0xC0 {
            units += 1;
        }
        if s[k] >= 0xF0 {
            units += 1;
        }
        k += 1;
    }
    units < 1 || units > SESSION_TITLE_MAX
}

// ---------------------------------------------------------------- redactPasswordQuery (desktop/browser/net-redact.ts)
fn lower(c: u8) -> u8 {
    if (65..=90).contains(&c) { c + 32 } else { c }
}

// s[at..at + lit.len()] equals the lower-case ASCII `lit` with ASCII case folding (`/i` without `u`).
fn ci_at(s: &[u8], at: usize, hi: usize, lit: &str) -> bool {
    let l = lit.as_bytes();
    if at + l.len() > hi {
        return false;
    }
    let mut k = 0;
    while k < l.len() {
        if lower(s[at + k]) != l[k] {
            return false;
        }
        k += 1;
    }
    true
}

// s[lo..hi] holds password, passwd, passcode or pwd.
fn has_word(s: &[u8], lo: usize, hi: usize) -> bool {
    let mut k = lo;
    while k < hi {
        if ci_at(s, k, hi, "password") || ci_at(s, k, hi, "passwd") || ci_at(s, k, hi, "passcode") || ci_at(s, k, hi, "pwd") {
            return true;
        }
        k += 1;
    }
    false
}

// The end of the run from `i` of `[^=&#\s]` (key, `eq` true) or `[^&#\s]` (value).
fn run_end(s: &[u8], i: usize, key: bool) -> usize {
    let mut k = i;
    while k < s.len() && s[k] != 38 && s[k] != 35 && !(key && s[k] == 61) && space_at(s, k) == 0 {
        k += 1;
    }
    k
}

// `([?&](?:[^=&#\s]*(?:password|passwd|passcode|pwd)[^=&#\s]*|pass)=)[^&#\s]*` (gi) -> `$1***`. The key run is
// maximal, so `=` must follow it; the value run is maximal.
pub fn redact_password_query(url: &str) -> String {
    let s = url.as_bytes();
    let n = s.len();
    let mut out = String::with_capacity(n);
    let mut run = 0;
    let mut i = 0;
    while i < n {
        if s[i] == 63 || s[i] == 38 {
            let q = run_end(s, i + 1, true);
            if q < n && s[q] == 61 && (has_word(s, i + 1, q) || (q - (i + 1) == 4 && ci_at(s, i + 1, q, "pass"))) {
                let v = run_end(s, q + 1, false);
                out.push_str(&url[run..q + 1]);
                out.push_str("***");
                run = v;
                i = v;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&url[run..n]);
    out
}
