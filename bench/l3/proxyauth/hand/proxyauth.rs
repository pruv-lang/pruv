// Hand Rust for Lair src/desktop/preview-proxy.ts (5f14b25b): local name, authority split, hop-by-hop table,
// Proxy-Authorization check, request gate order, default port, error reason pick.
// Bytes are walked as u8 / usize (LMAPHE-S1), never widened to i64.

// JS whitespace (trim / \s) at s[i..limit]: its byte width, or 0.
fn space_at(b: &[u8], i: usize, limit: usize) -> usize {
    let c = b[i];
    if (9..=13).contains(&c) || c == 32 { return 1; }
    if c == 194 && limit - i >= 2 && b[i + 1] == 160 { return 2; }
    if limit - i >= 3 {
        let d = b[i + 1];
        let e = b[i + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

// Width of the JS whitespace char that ends at b[..hi] (not before lo), or 0.
fn space_before(b: &[u8], lo: usize, hi: usize) -> usize {
    let mut w = 1;
    while w <= 3 && hi - lo >= w {
        if space_at(b, hi - w, hi) == w { return w; }
        w += 1;
    }
    0
}

fn trim_lo(b: &[u8]) -> usize {
    let n = b.len();
    let mut lo = 0;
    while lo < n {
        let w = space_at(b, lo, n);
        if w == 0 { break; }
        lo += w;
    }
    lo
}

fn trim_hi(b: &[u8], lo: usize) -> usize {
    let mut hi = b.len();
    while hi > lo {
        let w = space_before(b, lo, hi);
        if w == 0 { break; }
        hi -= w;
    }
    hi
}

// Node isIPv4 on b[lo..hi]: four dotted decimal octets 0..255 without leading zeros.
fn ipv4_range(b: &[u8], lo: usize, hi: usize) -> bool {
    let mut parts: usize = 0;
    let mut i = lo;
    while parts < 4 {
        let start = i;
        while i < hi && i - start < 3 && b[i].is_ascii_digit() { i += 1; }
        let digits = i - start;
        if digits == 0 { return false; }
        if digits > 1 && b[start] == b'0' { return false; }
        if digits == 3 {
            let (d0, d1, d2) = (b[start], b[start + 1], b[start + 2]);
            if d0 > b'2' || (d0 == b'2' && (d1 > b'5' || (d1 == b'5' && d2 > b'5'))) { return false; }
        }
        parts += 1;
        if parts < 4 {
            if i >= hi || b[i] != b'.' { return false; }
            i += 1;
        }
    }
    i == hi
}

pub fn is_ipv4(text: &str) -> bool {
    ipv4_range(text.as_bytes(), 0, text.len())
}

// ASCII lower-case compare of b[at..at + lit.len()] with `lit` (lit is lower case).
fn ci_at(b: &[u8], at: usize, lit: &[u8]) -> bool {
    let mut k = 0;
    while k < lit.len() {
        let c = b[at + k];
        let lower = if (65..=90).contains(&c) { c + 32 } else { c };
        if lower != lit[k] { return false; }
        k += 1;
    }
    true
}

pub fn is_local_name(host: &str) -> bool {
    let b = host.as_bytes();
    let mut lo = trim_lo(b);
    let mut hi = trim_hi(b, lo);
    if hi - lo >= 2 && b[lo] == b'[' && b[hi - 1] == b']' { lo += 1; hi -= 1; }
    if hi > lo && b[hi - 1] == b'.' { hi -= 1; }
    let n = hi - lo;
    if n == 9 && ci_at(b, lo, b"localhost") { return true; }
    if n >= 10 && ci_at(b, hi - 10, b".localhost") { return true; }
    if n == 3 && b[lo] == b':' && b[lo + 1] == b':' && b[lo + 2] == b'1' { return true; }
    n >= 4 && b[lo] == b'1' && b[lo + 1] == b'2' && b[lo + 2] == b'7' && b[lo + 3] == b'.' && ipv4_range(b, lo, hi)
}

// Index of the host/port colon of `host:port` in b[lo..hi] (the regex shape), or -1.
fn authority_colon(b: &[u8], lo: usize, hi: usize) -> i64 {
    if lo >= hi { return -1; }
    let mut colon = lo;
    if b[lo] == b'[' {
        if lo + 1 >= hi || b[lo + 1] == b']' { return -1; }
        let mut k = lo + 1;
        while k < hi && b[k] != b']' { k += 1; }
        if k >= hi || k + 1 >= hi || b[k + 1] != b':' { return -1; }
        colon = k + 1;
    } else {
        while colon < hi && b[colon] != b':' && b[colon] != b'[' && b[colon] != b']' { colon += 1; }
        if colon == lo || colon >= hi || b[colon] != b':' { return -1; }
    }
    let digits = hi - colon - 1;
    if digits < 1 || digits > 5 { return -1; }
    let mut k = colon + 1;
    while k < hi {
        if !b[k].is_ascii_digit() { return -1; }
        k += 1;
    }
    colon as i64
}

// The port of the digits b[from..hi], 0 when it is not in 1..65535.
fn port_value(b: &[u8], from: usize, hi: usize) -> i64 {
    let mut value: i64 = 0;
    let mut k = from;
    while k < hi {
        if !b[k].is_ascii_digit() { return 0; }
        value = value * 10 + i64::from(b[k] - b'0');
        k += 1;
    }
    if value > 0 && value < 65536 { value } else { 0 }
}

pub fn authority_port(text: &str) -> i64 {
    let b = text.as_bytes();
    let lo = trim_lo(b);
    let hi = trim_hi(b, lo);
    let colon = authority_colon(b, lo, hi);
    if colon < 0 { return 0; }
    port_value(b, colon as usize + 1, hi)
}

pub fn split_authority_ok(text: &str) -> bool {
    authority_port(text) > 0
}

pub fn authority_host(text: &str) -> String {
    let b = text.as_bytes();
    let lo = trim_lo(b);
    let hi = trim_hi(b, lo);
    let colon = authority_colon(b, lo, hi);
    if colon < 0 || port_value(b, colon as usize + 1, hi) == 0 { return String::new(); }
    text[lo..colon as usize].to_string()
}

// The fixed HOP_BY_HOP header names (Node hands them over lower-cased).
pub fn hop_by_hop(name: &str) -> bool {
    matches!(name, "connection" | "keep-alive" | "proxy-authenticate" | "proxy-authorization" | "proxy-connection"
        | "te" | "trailer" | "transfer-encoding" | "upgrade")
}

// Proxy-Authorization against the expected Basic text: equal length, then equal bytes. The constant-time compare
// (timingSafeEqual) stays on the host (KD-QH-3).
pub fn auth_ok(given: &str, expected: &str) -> bool {
    let (a, b) = (given.as_bytes(), expected.as_bytes());
    if a.len() != b.len() { return false; }
    let mut i = 0;
    while i < a.len() && a[i] == b[i] { i += 1; }
    i == a.len()
}

// Gate order of the request handler: 0 pass, else the status (407, 400, 501).
pub fn request_gate(authorized: bool, url_ok: bool, protocol_http: bool, has_upgrade: bool) -> i64 {
    if !authorized { return 407; }
    if !url_ok { return 400; }
    if !protocol_http || has_upgrade { return 501; }
    0
}

// Number(target.port || 80) for the digits Node's URL gives ("" when the port is the default); -1 outside that
// contract (a non-digit byte or more than 5 bytes).
pub fn default_port(port_text: &str) -> i64 {
    let b = port_text.as_bytes();
    if b.is_empty() { return 80; }
    if b.len() > 5 { return -1; }
    let mut value: i64 = 0;
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() { return -1; }
        value = value * 10 + i64::from(b[i] - b'0');
        i += 1;
    }
    value
}

// (error?.message) || (error?.code) || String(error): 1 message, 2 code, 3 the error text.
pub fn reason_pick(message: &str, code: &str) -> i64 {
    if !message.is_empty() { return 1; }
    if !code.is_empty() { return 2; }
    3
}
