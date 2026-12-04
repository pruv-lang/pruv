// LMAP-V hand Rust (written first): channel origins of Lair 657ef63e src/remote/shared.ts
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
fn trim_lo(t: &[u8]) -> i64 {
    let n = t.len() as i64;
    let mut lo: i64 = 0;
    while lo < n && is_space(t[lo as usize]) {
        lo += 1;
    }
    lo
}

// text.trim(): end of the kept bytes (>= lo)
fn trim_hi(t: &[u8], lo: i64) -> i64 {
    let mut hi = t.len() as i64;
    while hi > lo && is_space(t[(hi - 1) as usize]) {
        hi -= 1;
    }
    hi
}

// t[i..i + len(lit)] equals lit after ASCII lowering (`/i` on a lower-case literal)
fn eq_ci(t: &[u8], i: i64, lit: &[u8]) -> bool {
    let m = lit.len() as i64;
    if i + m > t.len() as i64 {
        return false;
    }
    let mut k: i64 = 0;
    while k < m {
        if lower(t[(i + k) as usize]) != lit[k as usize] {
            return false;
        }
        k += 1;
    }
    true
}

// `\d{1,5}` on t[a..b] read as a number, or -1
fn port_digits(t: &[u8], a: i64, b: i64) -> i64 {
    if b - a < 1 || b - a > 5 {
        return -1;
    }
    let mut v: i64 = 0;
    let mut k = a;
    while k < b {
        if !is_digit(t[k as usize]) {
            return -1;
        }
        v = v * 10 + (t[k as usize] - 48) as i64;
        k += 1;
    }
    v
}

// `${scheme}${host.toLowerCase()}` plus `:${port}` unless port == dflt (-1: no port)
fn origin_text(scheme: &str, t: &str, a: i64, b: i64, port: i64, dflt: i64) -> String {
    let mut s = String::with_capacity(scheme.len() + (b - a) as usize + 6);
    s.push_str(scheme);
    s = push_lower(s, t, a, b);
    if port != -1 && port != dflt {
        s.push(':');
        write!(s, "{}", port).unwrap();
    }
    s
}

// s + t[lo..hi] with A-Z lowered (ASCII toLowerCase, KD-1)
fn push_lower(mut s: String, t: &str, lo: i64, hi: i64) -> String {
    let b = t.as_bytes();
    let mut j: i64 = lo;
    while j < hi {
        if is_upper(b[j as usize]) {
            s.push(lower(b[j as usize]) as char);
            j += 1;
        } else {
            let r = j;
            while j < hi && !is_upper(b[j as usize]) {
                j += 1;
            }
            s.push_str(&t[r as usize..j as usize]);
        }
    }
    s
}

// ---------------------------------------------------------------- channelOrigin
// one label of host.split('.'): /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/ after lowering
fn label_ok(t: &[u8], a: i64, b: i64) -> bool {
    if b - a < 1 || b - a > 63 || !is_alnum(t[a as usize]) || !is_alnum(t[(b - 1) as usize]) {
        return false;
    }
    let mut k = a + 1;
    while k < b - 1 {
        if !is_alnum(t[k as usize]) && t[k as usize] != 45 {
            return false;
        }
        k += 1;
    }
    true
}

// host.length <= 253, host.includes('.'), every label ok, last label not /^\d+$/
fn host_ok(t: &[u8], a: i64, b: i64) -> bool {
    if b - a > 253 {
        return false;
    }
    let mut dots: i64 = 0;
    let mut start = a;
    let mut k = a;
    while k < b {
        if t[k as usize] == 46 {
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
        if !is_digit(t[j as usize]) {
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
    if e > p && t[(e - 1) as usize] == 47 {
        e -= 1;
    }
    if e == p {
        return None;
    }
    let mut c: i64 = -1;
    let mut k = p;
    while k < e {
        if !is_auth(t[k as usize]) {
            return None;
        }
        if c == -1 && t[k as usize] == 58 {
            c = k;
        }
        k += 1;
    }
    // /^([^:]+)(?::(\d{1,5}))?$/
    let mut port: i64 = -1;
    let mut h = e;
    if c != -1 {
        port = port_digits(t, c + 1, e);
        if port == -1 {
            return None;
        }
        h = c;
    }
    if h == p || !host_ok(t, p, h) {
        return None;
    }
    if port != -1 && (port < 1 || port > 65535) {
        return None;
    }
    Some(origin_text("https://", text, p, h, port, 443))
}

// ---------------------------------------------------------------- loopback origins
// end of `127\.0\.0\.1|localhost` (or `\[::1\]` when v6) at p, or -1
fn loop_host_end(t: &[u8], p: i64, v6: bool) -> i64 {
    if eq_ci(t, p, b"127.0.0.1") || eq_ci(t, p, b"localhost") {
        return p + 9;
    }
    if v6 && eq_ci(t, p, b"[::1]") {
        return p + 5;
    }
    -1
}

// (?::(\d{1,5}))?\/?$ after the host at q: the port (-1: none), or -2 when it does not match
fn port_tail(t: &[u8], q: i64, hi: i64) -> i64 {
    let mut e = hi;
    if e > q && t[(e - 1) as usize] == 47 {
        e -= 1;
    }
    if q == e {
        return -1;
    }
    if t[q as usize] != 58 {
        return -2;
    }
    let v = port_digits(t, q + 1, e);
    if v == -1 {
        return -2;
    }
    v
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
    let q = loop_host_end(t, p, false);
    if q == -1 {
        return None;
    }
    let port = port_tail(t, q, hi);
    if port == -2 {
        return None;
    }
    if port == -1 {
        return Some(origin_text("http://", text, p, q, -1, 80));
    }
    if port < 1 || port > 65535 {
        return None;
    }
    Some(origin_text("http://", text, p, q, port, 80))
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
    let q = loop_host_end(t, p, true);
    if q == -1 {
        return None;
    }
    let mut port = port_tail(t, q, hi);
    if port == -2 {
        return None;
    }
    if port == -1 {
        port = 80;
    }
    if port < 1 || port > 65535 {
        return None;
    }
    Some(origin_text("http://", text, p, q, port, 80))
}

// ---------------------------------------------------------------- hostKnowsSessionProject
// features?.includes(GUEST_FEATURE_SESSION_PROJECT)
fn has_session_project(features: &Vec<String>) -> bool {
    let name = "session-project"; // GUEST_FEATURE_SESSION_PROJECT (local constant)
    let mut i: i64 = 0;
    while i < features.len() as i64 {
        if features[i as usize] == name {
            return true;
        }
        i += 1;
    }
    false
}

// driver (LMAPV-G1): state 0 = null (local host, always true), 1 = undefined (false), 2 = the list
pub fn host_knows_session_project_test(state: i64, features: &Vec<String>) -> bool {
    if state == 0 {
        return true;
    }
    if state == 1 {
        return false;
    }
    has_session_project(features)
}
