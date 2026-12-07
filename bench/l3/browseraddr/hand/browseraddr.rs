// LMAP-TB hand Rust: Lair src/desktop/browser/address.ts (6fc47362c) isLocalUrl host half, normalizeAddress decision
// half, openAddress verdict, the refuse text cut. Written first. Texts are UTF-8 `&str`; positions are `usize`; bytes are
// `u8` (LMAPHE-S1). `new URL(..)` stays host (LMAPBE-G1): the host passes the lowercased hostname / protocol.
#![allow(dead_code)]

/// What the input text asks for before any URL parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddrPlan { Refuse, LocalPort, AsIs, NoScheme }

/// The verdict after the host parsed the final URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finish { Refuse, Keep, Host(String) }

/// The verdict of `openAddress`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Open { Normalize, Guest, Outside, Inside(String) }

/// Byte length of a JS white space / line terminator char starting at `k` within t[k..hi), 0 if none.
fn space_at(t: &[u8], k: usize, hi: usize) -> usize {
    let c = t[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 0xC2 && k + 1 < hi && t[k + 1] == 0xA0 {
        return 2;
    }
    if k + 2 < hi {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return 3;
        }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at `hi` within t[lo..hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if hi - lo >= 2 && t[hi - 2] == 0xC2 && c == 0xA0 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 0xE1 && d == 0x9A && c == 0x80)
            || (a == 0xE2 && d == 0x80 && ((c >= 0x80 && c <= 0x8A) || c == 0xA8 || c == 0xA9 || c == 0xAF))
            || (a == 0xE2 && d == 0x81 && c == 0x9F)
            || (a == 0xE3 && d == 0x80 && c == 0x80)
            || (a == 0xEF && d == 0xBB && c == 0xBF)
        {
            return 3;
        }
    }
    0
}

/// `input.trim()` as a byte range start.
fn trim_start(t: &[u8]) -> usize {
    let n = t.len();
    let mut lo = 0;
    while lo < n {
        let s = space_at(t, lo, n);
        if s == 0 {
            break;
        }
        lo += s;
    }
    lo
}

/// `input.trim()` as a byte range end (after `lo`).
fn trim_end(t: &[u8], lo: usize) -> usize {
    let mut hi = t.len();
    while hi > lo {
        let s = space_before(t, lo, hi);
        if s == 0 {
            break;
        }
        hi -= s;
    }
    hi
}

/// `input.trim()`.
fn trimmed(input: &str) -> &str {
    let t = input.as_bytes();
    let lo = trim_start(t);
    let hi = trim_end(t, lo);
    &input[lo..hi]
}

fn is_digit(b: u8) -> bool { b >= 48 && b <= 57 }

/// `^\d{1,5}$` (ASCII digits only: no `u` flag).
fn is_port_text(t: &[u8]) -> bool {
    if t.is_empty() || t.len() > 5 {
        return false;
    }
    for &b in t {
        if !is_digit(b) {
            return false;
        }
    }
    true
}

/// `/^[a-z][a-z0-9+.-]*:/i.test(t)`.
fn has_scheme(t: &[u8]) -> bool {
    if t.is_empty() || !t[0].is_ascii_alphabetic() {
        return false;
    }
    let mut k = 1;
    while k < t.len() {
        let b = t[k];
        if b == 58 {
            return true;
        }
        if !(b.is_ascii_alphanumeric() || b == 43 || b == 46 || b == 45) {
            return false;
        }
        k += 1;
    }
    false
}

/// `/^[^/\s:]+:\d+(?:[/?#]|$)/.test(t)`: a host and a port, no scheme.
fn is_host_port(t: &[u8]) -> bool {
    let n = t.len();
    let mut k = 0;
    while k < n {
        let b = t[k];
        if b == 47 || b == 58 || space_at(t, k, n) != 0 {
            break;
        }
        k += 1;
    }
    if k == 0 || k >= n || t[k] != 58 {
        return false;
    }
    k += 1;
    let digits = k;
    while k < n && is_digit(t[k]) {
        k += 1;
    }
    if k == digits {
        return false;
    }
    k == n || t[k] == 47 || t[k] == 63 || t[k] == 35
}

/// UTF-16 units of the UTF-8 text `t`, counted from the bytes once; stops early past `limit`.
fn units_over(t: &[u8], limit: usize) -> bool {
    let mut units = 0;
    for &b in t {
        if b < 128 || b >= 192 {
            units += 1;
        }
        if b >= 240 {
            units += 1;
        }
        if units > limit {
            return true;
        }
    }
    false
}

/// `normalizeAddress` before the URL parse: what the trimmed input asks for.
pub fn address_plan(input: &str) -> AddrPlan {
    let t = input.as_bytes();
    let lo = trim_start(t);
    let hi = trim_end(t, lo);
    let text = &t[lo..hi];
    if text.is_empty() || units_over(text, 2048) {
        return AddrPlan::Refuse;
    }
    if is_port_text(text) {
        return AddrPlan::LocalPort;
    }
    if has_scheme(text) && !is_host_port(text) {
        return AddrPlan::AsIs;
    }
    AddrPlan::NoScheme
}

/// `http://localhost:<n>` for a `LocalPort` plan.
pub fn port_address(input: &str) -> String {
    let text = trimmed(input);
    let mut out = String::with_capacity(17 + text.len());
    out.push_str("http://localhost:");
    out.push_str(text);
    out
}

/// `isLocalUrl` after the host parse: `host` is the lowercased `hostname`.
pub fn is_local_host(host: &str) -> bool {
    let mut b = host.as_bytes();
    if b.len() >= 2 && b[0] == 91 && b[b.len() - 1] == 93 {
        b = &b[1..b.len() - 1];
    }
    if !b.is_empty() && b[b.len() - 1] == 46 {
        b = &b[..b.len() - 1];
    }
    if b == b"localhost" || b == b"::1" || b.ends_with(b".localhost") {
        return true;
    }
    if b.len() < 4 || &b[..4] != b"127." {
        return false;
    }
    let mut k = 4;
    let mut part = 0;
    while part < 3 {
        let start = k;
        while k < b.len() && is_digit(b[k]) {
            k += 1;
        }
        if k == start || k - start > 3 {
            return false;
        }
        part += 1;
        if part < 3 {
            if k >= b.len() || b[k] != 46 {
                return false;
            }
            k += 1;
        }
    }
    k == b.len()
}

/// `normalizeAddress` after the URL parse: `protocol` is `url.protocol`, `hostname` is `url.hostname`.
pub fn finish_address(protocol: &str, hostname: &str) -> Finish {
    if protocol != "http:" && protocol != "https:" {
        return Finish::Refuse;
    }
    if hostname == "0.0.0.0" {
        return Finish::Host(String::from("127.0.0.1"));
    }
    if hostname == "[::]" {
        return Finish::Host(String::from("[::1]"));
    }
    Finish::Keep
}

/// `openAddress` verdict: `inside` / `out_inside` are the host's `fileInside` answers in order.
pub fn open_address(is_file: bool, guest: bool, inside: &Option<String>, out_inside: &Option<String>) -> Open {
    if !is_file {
        return Open::Normalize;
    }
    if guest {
        return Open::Guest;
    }
    match inside {
        Some(path) => Open::Inside(path.clone()),
        None => match out_inside {
            Some(path) => Open::Inside(path.clone()),
            None => Open::Outside,
        },
    }
}

/// `input.trim().slice(0, 200)`: the first 200 UTF-16 units of the trimmed text. A surrogate pair cut in the middle has
/// no UTF-8 form: the pair is dropped (KD-1).
pub fn refuse_text(input: &str) -> String {
    let t = input.as_bytes();
    let lo = trim_start(t);
    let hi = trim_end(t, lo);
    let mut units = 0;
    let mut k = lo;
    while k < hi {
        let b = t[k];
        if b < 128 || b >= 192 {
            let width = if b >= 240 { 2 } else { 1 };
            if units + width > 200 {
                break;
            }
            units += width;
        }
        k += 1;
    }
    String::from(&input[lo..k])
}
