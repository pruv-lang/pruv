// LMAP-W hand Rust (written first): serve arguments of Lair dc75b4738 src/remote/route-guide.ts, remoteHost of
// src/backend/git-settings.ts and percentDecodedPath of src/backend/files.ts. The regexes and decodeURIComponent are
// byte loops. ASCII rules where the TS uses Unicode ones (KD-1 trim / \s, KD-2 toLowerCase); ports are i64 in the safe
// integer range (KD-3, KD-4); README.md has the rows.
#![allow(dead_code)]

// ---------------------------------------------------------------- route-guide.ts isValidServePort (l38), DEFAULT_TAILSCALE_SERVE_PORT (l36)
// typeof value === 'number' && Number.isInteger(value) && 1 <= value <= 65535 (the type checks are the i64 boundary, KD-4)
pub fn is_valid_serve_port(value: i64) -> bool {
    value >= 1 && value <= 65535
}

// DEFAULT_TAILSCALE_SERVE_PORT (l36), the servePort default of the four fns below
pub fn default_tailscale_serve_port() -> i64 {
    443
}

// ---------------------------------------------------------------- git-settings.ts remoteHost (l140)
// ASCII `\s` / trim set (KD-1: JS adds the Unicode spaces)
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// [a-z] under /i
fn is_alpha(b: u8) -> bool {
    (b >= 65 && b <= 90) || (b >= 97 && b <= 122)
}

// [a-z0-9+.-] under /i
fn is_scheme_byte(b: u8) -> bool {
    is_alpha(b) || (b >= 48 && b <= 57) || b == 43 || b == 46 || b == 45
}

pub struct Span {
    pub lo: usize,
    pub hi: usize,
}

// `[^@/\s]{min,}@` from p: the index after the `@`
fn user_end(t: &str, p: usize, hi: usize, min: usize) -> Option<usize> {
    let b = t.as_bytes();
    let mut k = p;
    while k < hi && b[k] != 64 && b[k] != 47 && !is_space(b[k]) {
        k += 1;
    }
    if k < hi && b[k] == 64 && k - p >= min {
        return Some(k + 1);
    }
    None
}

// `(\[[^\]]+\]|[^/:?#\s]+)` from p: the end
fn url_host_end(t: &str, p: usize, hi: usize) -> Option<usize> {
    let b = t.as_bytes();
    if p < hi && b[p] == 91 {
        let mut k = p + 1;
        while k < hi && b[k] != 93 {
            k += 1;
        }
        if k < hi && k > p + 1 {
            return Some(k + 1);
        }
    }
    let mut k = p;
    while k < hi {
        let c = b[k];
        if c == 47 || c == 58 || c == 63 || c == 35 || is_space(c) {
            break;
        }
        k += 1;
    }
    if k > p {
        return Some(k);
    }
    None
}

// /^[a-z][a-z0-9+.-]*:\/\/(?:[^@/\s]*@)?(\[[^\]]+\]|[^/:?#\s]+)/i on t[lo..hi]: the group span
fn url_host(t: &str, lo: usize, hi: usize) -> Option<Span> {
    let b = t.as_bytes();
    if lo >= hi || !is_alpha(b[lo]) {
        return None;
    }
    let mut k = lo + 1;
    while k < hi && is_scheme_byte(b[k]) {
        k += 1;
    }
    if k + 3 > hi || b[k] != 58 || b[k + 1] != 47 || b[k + 2] != 47 {
        return None;
    }
    let p = k + 3;
    if let Some(u) = user_end(t, p, hi, 0) {
        if let Some(e) = url_host_end(t, u, hi) {
            return Some(Span { lo: u, hi: e });
        }
    }
    if let Some(e) = url_host_end(t, p, hi) {
        return Some(Span { lo: p, hi: e });
    }
    None
}

// `([^/:\s]+):(?!\/\/)` from p: the end of the group
fn scp_host_end(t: &str, p: usize, hi: usize) -> Option<usize> {
    let b = t.as_bytes();
    let mut k = p;
    while k < hi && b[k] != 47 && b[k] != 58 && !is_space(b[k]) {
        k += 1;
    }
    if k > p && k < hi && b[k] == 58 && !(k + 2 < hi && b[k + 1] == 47 && b[k + 2] == 47) {
        return Some(k);
    }
    None
}

// /^(?:[^@/\s]+@)?([^/:\s]+):(?!\/\/)/ on t[lo..hi]: the group span
fn scp_host(t: &str, lo: usize, hi: usize) -> Option<Span> {
    if let Some(u) = user_end(t, lo, hi, 1) {
        if let Some(e) = scp_host_end(t, u, hi) {
            return Some(Span { lo: u, hi: e });
        }
    }
    if let Some(e) = scp_host_end(t, lo, hi) {
        return Some(Span { lo, hi: e });
    }
    None
}

// `.length` of t[lo..hi] in UTF-16 code units: one per lead byte, two for a 4-byte sequence
fn utf16_len(t: &str, lo: usize, hi: usize) -> usize {
    let b = t.as_bytes();
    let mut n = 0;
    let mut k = lo;
    while k < hi {
        let c = b[k];
        if c < 128 || c >= 192 {
            n += 1;
        }
        if c >= 240 {
            n += 1;
        }
        k += 1;
    }
    n
}

pub fn remote_host(raw: &str) -> Option<String> {
    let t = raw.as_bytes();
    let mut lo = 0;
    let mut hi = raw.len();
    while lo < hi && is_space(t[lo]) {
        lo += 1;
    }
    while hi > lo && is_space(t[hi - 1]) {
        hi -= 1;
    }
    let mut a: usize = 0;
    let mut b: usize = 0;
    match url_host(raw, lo, hi) {
        Some(h) => {
            a = h.lo;
            b = h.hi;
        }
        None => match scp_host(raw, lo, hi) {
            Some(h) => {
                if utf16_len(raw, h.lo, h.hi) <= 1 {
                    return None;
                }
                a = h.lo;
                b = h.hi;
            }
            None => {
                return None;
            }
        },
    }
    // .toLowerCase().replace(/^\[|\]$/g, ''): runs without A-Z copied, each A-Z pushed lower-cased (KD-2)
    if a < b && t[a] == 91 {
        a += 1;
    }
    if b > a && t[b - 1] == 93 {
        b -= 1;
    }
    let mut s = String::with_capacity(b - a);
    let mut run = a;
    let mut k = a;
    while k < b {
        let c = t[k];
        if c >= 65 && c <= 90 {
            s.push_str(&raw[run..k]);
            s.push((c + 32) as char);
            run = k + 1;
        }
        k += 1;
    }
    s.push_str(&raw[run..b]);
    if s == "ssh.github.com" {
        return Some(String::from("github.com"));
    }
    Some(s)
}

// ---------------------------------------------------------------- files.ts percentDecodedPath (l360)
fn hex_val(b: u8) -> Option<u8> {
    if b >= 48 && b <= 57 {
        return Some(b - 48);
    }
    if b >= 97 && b <= 102 {
        return Some(b - 87);
    }
    if b >= 65 && b <= 70 {
        return Some(b - 55);
    }
    None
}

// `%XX` at k: the byte
fn escape_at(t: &str, k: usize) -> Option<u8> {
    let b = t.as_bytes();
    if k + 3 <= t.len() && b[k] == 37 {
        if let Some(h) = hex_val(b[k + 1]) {
            if let Some(l) = hex_val(b[k + 2]) {
                return Some(h * 16 + l);
            }
        }
    }
    None
}

// /%[0-9a-f]{2}/i.test(src)
fn has_escape(t: &str) -> bool {
    let mut k = 0;
    while k + 3 <= t.len() {
        if let Some(_) = escape_at(t, k) {
            return true;
        }
        k += 1;
    }
    false
}

// escapes in a UTF-8 sequence led by b0 (decodeURIComponent): 1, 2, 3 or 4; None when b0 leads none
fn seq_len(b0: u8) -> Option<usize> {
    if b0 < 128 {
        return Some(1);
    }
    if b0 >= 194 && b0 <= 223 {
        return Some(2);
    }
    if b0 >= 224 && b0 <= 239 {
        return Some(3);
    }
    if b0 >= 240 && b0 <= 244 {
        return Some(4);
    }
    None
}

// the scalar of the escaped sequence at k (its lead b0, seq_len(b0) >= 2), None when a continuation is missing or
// the sequence is overlong, a surrogate or above U+10FFFF (u64: Pruv has no u32)
fn decode_at(t: &str, k: usize, b0: u8) -> Option<u64> {
    let mut lo1: u8 = 128;
    let mut hi1: u8 = 191;
    if b0 == 224 {
        lo1 = 160;
    }
    if b0 == 237 {
        hi1 = 159;
    }
    if b0 == 240 {
        lo1 = 144;
    }
    if b0 == 244 {
        hi1 = 143;
    }
    let b1 = escape_at(t, k + 3)?;
    if b1 < lo1 || b1 > hi1 {
        return None;
    }
    if b0 < 224 {
        return Some((u64::from(b0) - 192) * 64 + (u64::from(b1) - 128));
    }
    let b2 = escape_at(t, k + 6)?;
    if b2 < 128 || b2 > 191 {
        return None;
    }
    if b0 < 240 {
        return Some(((u64::from(b0) - 224) * 64 + (u64::from(b1) - 128)) * 64 + (u64::from(b2) - 128));
    }
    let b3 = escape_at(t, k + 9)?;
    if b3 < 128 || b3 > 191 {
        return None;
    }
    Some((((u64::from(b0) - 240) * 64 + (u64::from(b1) - 128)) * 64 + (u64::from(b2) - 128)) * 64 + (u64::from(b3) - 128))
}

pub fn percent_decoded_path(src: &str) -> Option<String> {
    if !has_escape(src) {
        return None;
    }
    let t = src.as_bytes();
    let n = src.len();
    let mut s = String::with_capacity(n);
    let mut run = 0;
    let mut k = 0;
    while k < n {
        if t[k] == 37 {
            s.push_str(&src[run..k]);
            let b0 = escape_at(src, k)?;
            let w = seq_len(b0)?;
            let mut cp = u64::from(b0);
            if w > 1 {
                cp = decode_at(src, k, b0)?;
            }
            s.push(char::from_u32(cp as u32).unwrap());
            k += 3 * w;
            run = k;
        } else {
            k += 1;
        }
    }
    s.push_str(&src[run..n]);
    if s == src {
        return None;
    }
    Some(s)
}

// ---------------------------------------------------------------- ARGS (route-guide.ts l42..l50)
// `--https=${servePort}`
fn https_flag(serve_port: i64) -> String {
    let mut s = String::with_capacity(32);
    s.push_str("--https=");
    s.push_str(&serve_port.to_string());
    s
}

// `http://127.0.0.1:${port}`
fn local_target(port: i64) -> String {
    let mut s = String::with_capacity(40);
    s.push_str("http://127.0.0.1:");
    s.push_str(&port.to_string());
    s
}

pub fn tailscale_serve_args(port: i64, serve_port: i64) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(String::from("serve"));
    v.push(String::from("--bg"));
    v.push(https_flag(serve_port));
    v.push(local_target(port));
    v
}

pub fn tailscale_serve_off_args(serve_port: i64) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(String::from("serve"));
    v.push(https_flag(serve_port));
    v.push(String::from("--set-path=/"));
    v.push(String::from("off"));
    v
}

// ` ${word}`. The words are at most 34 bytes; the 2^40 guard is the Pruv push bound, kept for the same shape.
fn push_word(s: &mut String, w: &str) {
    if s.len() + 4 + w.len() > 1099511627776 {
        return;
    }
    s.push(' ');
    s.push_str(w);
}

// `tailscale ${args.join(' ')}`
fn command_of(args: Vec<String>) -> String {
    let mut s = String::with_capacity(96);
    s.push_str("tailscale");
    let mut i = 0;
    while i < args.len() {
        push_word(&mut s, &args[i]);
        i += 1;
    }
    s
}

pub fn tailscale_serve_command(port: i64, serve_port: i64) -> String {
    command_of(tailscale_serve_args(port, serve_port))
}

pub fn tailscale_serve_off_command(serve_port: i64) -> String {
    command_of(tailscale_serve_off_args(serve_port))
}
