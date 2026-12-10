// LMAP-ACT hand Rust (written first): channel origins of Lair dc75b4738 src/remote/shared.ts
// (channelOrigin, sshTunnelOrigin, guestChannelOrigin, developmentLoopbackOrigin, hostKnowsSessionProject).
// The regexes are byte loops; trim and case mapping are ASCII (KD-1 in README.md). root.pruv has the same structure.
#![allow(dead_code)]
use std::fmt::Write;

// ---------------------------------------------------------------- byte classes
// ASCII trim set (KD-1: JS trim adds the Unicode spaces)
fn is_space(b: u8) -> bool { b == 32 || (b >= 9 && b <= 13) }
fn is_upper(b: u8) -> bool { b >= 65 && b <= 90 }
fn is_digit(b: u8) -> bool { b >= 48 && b <= 57 }
// [a-z0-9] after ASCII lowering
fn is_alnum(b: u8) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
fn lower(b: u8) -> u8 { if is_upper(b) { b + 32 } else { b } }
// one byte of [^/?#@\s] (ASCII \s, KD-1)
fn is_auth(b: u8) -> bool { b != 47 && b != 63 && b != 35 && b != 64 && !is_space(b) }

// ---------------------------------------------------------------- shared helpers
// text.trim(): first kept byte
fn trim_lo(t: &[u8]) -> usize {
    let n = t.len();
    let mut lo: usize = 0;
    while lo < n && is_space(t[lo]) {
        lo += 1;
    }
    lo
}

// text.trim(): end of the kept bytes (>= lo)
fn trim_hi(t: &[u8], lo: usize) -> usize {
    let mut hi = t.len();
    while hi > lo && is_space(t[hi - 1]) {
        hi -= 1;
    }
    hi
}

// t[i..i + len(lit)] equals lit after ASCII lowering (`/i` on a lower-case literal)
fn eq_ci(t: &[u8], i: usize, lit: &[u8]) -> bool {
    let m = lit.len();
    if i + m > t.len() {
        return false;
    }
    let mut k: usize = 0;
    while k < m {
        if lower(t[i + k]) != lit[k] {
            return false;
        }
        k += 1;
    }
    true
}

// `\d{1,5}` on t[a..b] read as a number, None when it is not 1..5 digits
fn port_digits(t: &[u8], a: usize, b: usize) -> Option<usize> {
    if b - a < 1 || b - a > 5 {
        return None;
    }
    let mut v: usize = 0;
    let mut k = a;
    while k < b {
        if !is_digit(t[k]) {
            return None;
        }
        v = v * 10 + (t[k] - 48) as usize;
        k += 1;
    }
    Some(v)
}

// s + t[lo..hi] with A-Z lowered (ASCII toLowerCase, KD-1)
fn push_lower(mut s: String, t: &str, lo: usize, hi: usize) -> String {
    let b = t.as_bytes();
    let mut j = lo;
    while j < hi {
        if is_upper(b[j]) {
            s.push(lower(b[j]) as char);
            j += 1;
        } else {
            let r = j;
            while j < hi && !is_upper(b[j]) {
                j += 1;
            }
            s.push_str(&t[r..j]);
        }
    }
    s
}

// `${scheme}${host.toLowerCase()}` plus `:${port}` when there is a port other than dflt
fn origin_text(scheme: &str, t: &str, a: usize, b: usize, port: Option<usize>, dflt: usize) -> String {
    let mut s = String::with_capacity(scheme.len() + (b - a) + 6);
    s.push_str(scheme);
    s = push_lower(s, t, a, b);
    if let Some(n) = port {
        if n != dflt {
            s.push(':');
            write!(s, "{}", n).unwrap();
        }
    }
    s
}

// ---------------------------------------------------------------- channelOrigin
// one label of host.split('.'): /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/ after lowering
fn label_ok(t: &[u8], a: usize, b: usize) -> bool {
    if b - a < 1 || b - a > 63 || !is_alnum(t[a]) || !is_alnum(t[b - 1]) {
        return false;
    }
    let mut k = a + 1;
    while k < b - 1 {
        if !is_alnum(t[k]) && t[k] != 45 {
            return false;
        }
        k += 1;
    }
    true
}

// host.length <= 253, host.includes('.'), every label ok, last label not /^\d+$/
fn host_ok(t: &[u8], a: usize, b: usize) -> bool {
    if b - a > 253 {
        return false;
    }
    let mut dots: usize = 0;
    let mut start = a;
    let mut k = a;
    while k < b {
        if t[k] == 46 {
            if !label_ok(t, start, k) {
                return false;
            }
            dots += 1;
            start = k + 1;
        }
        k += 1;
    }
    if dots == 0 || !label_ok(t, start, b) {
        return false;
    }
    let mut j = start;
    while j < b {
        if !is_digit(t[j]) {
            return true;
        }
        j += 1;
    }
    false
}

pub fn channel_origin(text: &str) -> Option<String> {
    let t = text.as_bytes();
    let lo = trim_lo(t);
    let hi = trim_hi(t, lo);
    // /^https:\/\/([^/?#@\s]+)\/?$/i
    if !eq_ci(t, lo, b"https://") {
        return None;
    }
    let p = lo + 8;
    let mut e = hi;
    if e > p && t[e - 1] == 47 {
        e -= 1;
    }
    if e == p {
        return None;
    }
    let mut colon: Option<usize> = None;
    let mut k = p;
    while k < e {
        if !is_auth(t[k]) {
            return None;
        }
        if colon.is_none() && t[k] == 58 {
            colon = Some(k);
        }
        k += 1;
    }
    // /^([^:]+)(?::(\d{1,5}))?$/
    let mut port: Option<usize> = None;
    let mut h = e;
    if let Some(c) = colon {
        match port_digits(t, c + 1, e) {
            Some(v) => port = Some(v),
            None => return None,
        }
        h = c;
    }
    if h == p || !host_ok(t, p, h) {
        return None;
    }
    if let Some(n) = port {
        if n < 1 || n > 65535 {
            return None;
        }
    }
    Some(origin_text("https://", text, p, h, port, 443))
}

// ---------------------------------------------------------------- loopback origins
// end of `127\.0\.0\.1|localhost` (or `\[::1\]` when v6) at p
fn loop_host_end(t: &[u8], p: usize, v6: bool) -> Option<usize> {
    if eq_ci(t, p, b"127.0.0.1") || eq_ci(t, p, b"localhost") {
        return Some(p + 9);
    }
    if v6 && eq_ci(t, p, b"[::1]") {
        return Some(p + 5);
    }
    None
}

// (?::(\d{1,5}))?\/?$ after the host
pub enum PortTail {
    Bad,
    Bare,
    Port(usize),
}

fn port_tail(t: &[u8], q: usize, hi: usize) -> PortTail {
    let mut e = hi;
    if e > q && t[e - 1] == 47 {
        e -= 1;
    }
    if q == e {
        return PortTail::Bare;
    }
    if t[q] != 58 {
        return PortTail::Bad;
    }
    match port_digits(t, q + 1, e) {
        Some(v) => PortTail::Port(v),
        None => PortTail::Bad,
    }
}

fn ssh_tunnel_origin(text: &str) -> Option<String> {
    let t = text.as_bytes();
    let lo = trim_lo(t);
    let hi = trim_hi(t, lo);
    // /^http:\/\/(127\.0\.0\.1|localhost)(?::(\d{1,5}))?\/?$/i
    if !eq_ci(t, lo, b"http://") {
        return None;
    }
    let p = lo + 7;
    let q = match loop_host_end(t, p, false) {
        Some(q) => q,
        None => return None,
    };
    match port_tail(t, q, hi) {
        PortTail::Bad => None,
        PortTail::Bare => Some(origin_text("http://", text, p, q, None, 80)),
        PortTail::Port(n) => {
            if n < 1 || n > 65535 {
                return None;
            }
            Some(origin_text("http://", text, p, q, Some(n), 80))
        }
    }
}

pub fn guest_channel_origin(text: &str) -> Option<String> {
    match channel_origin(text) {
        Some(o) => Some(o),
        None => ssh_tunnel_origin(text),
    }
}

pub fn development_loopback_origin(text: &str) -> Option<String> {
    let t = text.as_bytes();
    let lo = trim_lo(t);
    let hi = trim_hi(t, lo);
    // /^http:\/\/(127\.0\.0\.1|localhost|\[::1\])(?::(\d{1,5}))?\/?$/i
    if !eq_ci(t, lo, b"http://") {
        return None;
    }
    let p = lo + 7;
    let q = match loop_host_end(t, p, true) {
        Some(q) => q,
        None => return None,
    };
    match port_tail(t, q, hi) {
        PortTail::Bad => None,
        PortTail::Bare => Some(origin_text("http://", text, p, q, Some(80), 80)),
        PortTail::Port(n) => {
            if n < 1 || n > 65535 {
                return None;
            }
            Some(origin_text("http://", text, p, q, Some(n), 80))
        }
    }
}

// ---------------------------------------------------------------- hostKnowsSessionProject
// `features: readonly string[] | null | undefined`
pub enum Features<'a> {
    Null,
    Missing,
    List(&'a [String]),
}

// features.includes(GUEST_FEATURE_SESSION_PROJECT)
fn has_session_project(names: &[String]) -> bool {
    let name = "session-project"; // GUEST_FEATURE_SESSION_PROJECT (local constant)
    let n = names.len();
    let mut i: usize = 0;
    while i < n {
        if names[i] == name {
            return true;
        }
        i += 1;
    }
    false
}

// null = the local host (always true), undefined = false, else the list
pub fn host_knows_session_project(features: Features) -> bool {
    match features {
        Features::Null => true,
        Features::Missing => false,
        Features::List(names) => has_session_project(names),
    }
}
