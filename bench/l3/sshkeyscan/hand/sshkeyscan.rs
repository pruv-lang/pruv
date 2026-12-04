// LMAP-BV hand Rust (written first): Lair e148099a src/desktop/remote-routes/ssh-connect.ts parseKeyscanOutput
// (l105-113), the known_hosts pattern and line test of knownHostsHas (l125-129), UUID (l145) and the planOf checks (l151,
// l157, l159), and src/desktop/x11-window-state.ts the xprop parse (l17-22). The regexes are byte loops.
// parseSshPublicKey and its helpers are copied unchanged from bench/l3/sshline/hand/sshline.rs (LMAP-Q; ssh-route.ts is
// the same at 657ef63e and e148099a). README.md has the structure table.
#![allow(dead_code)]
use std::fmt::Write;

// ---------------------------------------------------------------- copied from bench/l3/sshline (unchanged)
fn is_digit(b: u8) -> bool { b >= 48 && b <= 57 }
fn is_alnum(b: u8) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
// ASCII `\s` / trim set (KD-1: JS adds the Unicode spaces)
fn is_space(b: u8) -> bool { b == 32 || (b >= 9 && b <= 13) }

// ---------------------------------------------------------------- key type table (KEY_PREFIX)
// isKeyType on t[lo..hi]: the code of the listed type, or -1.
fn key_type_in(t: &[u8], lo: i64, hi: i64) -> i64 {
    if hi - lo == 11 && &t[lo as usize..lo as usize + 11] == b"ssh-ed25519" {
        return 0;
    }
    if hi - lo == 19 && &t[lo as usize..lo as usize + 19] == b"ecdsa-sha2-nistp256" {
        return 1;
    }
    if hi - lo == 7 && &t[lo as usize..lo as usize + 7] == b"ssh-rsa" {
        return 2;
    }
    -1
}
// base64.startsWith(KEY_PREFIX[type]) on t[lo..hi]
fn has_key_prefix(t: &[u8], lo: i64, hi: i64, code: i64) -> bool {
    if code == 0 {
        return hi - lo >= 20 && &t[lo as usize..lo as usize + 20] == b"AAAAC3NzaC1lZDI1NTE5";
    }
    if code == 1 {
        return hi - lo >= 31 && &t[lo as usize..lo as usize + 31] == b"AAAAE2VjZHNhLXNoYTItbmlzdHAyNTY";
    }
    code == 2 && hi - lo >= 15 && &t[lo as usize..lo as usize + 15] == b"AAAAB3NzaC1yc2E"
}

fn push_key_type(mut s: String, code: i64) -> String {
    if code == 0 {
        s.push_str("ssh-ed25519");
    } else if code == 1 {
        s.push_str("ecdsa-sha2-nistp256");
    } else {
        s.push_str("ssh-rsa");
    }
    s
}
// ---------------------------------------------------------------- parseSshPublicKey
pub struct SshPublicKey {
    pub key_type: i64,
    pub base64: String,
    pub line: String,
}

// BASE64 /^[A-Za-z0-9+/]+={0,2}$/ on t[lo..hi]
fn base64_ok(t: &[u8], lo: i64, hi: i64) -> bool {
    let mut i: i64 = lo;
    while i < hi && (is_alnum(t[i as usize]) || t[i as usize] == 43 || t[i as usize] == 47) {
        i += 1;
    }
    if i == lo {
        return false;
    }
    let body = i;
    while i < hi && i - body < 2 && t[i as usize] == 61 {
        i += 1;
    }
    i == hi
}

// JS `.length` of valid UTF-8 t[lo..hi]: one unit per lead byte, two for a 4-byte sequence.
fn utf16_len(t: &[u8], lo: i64, hi: i64) -> i64 {
    let mut units: i64 = 0;
    let mut k: i64 = lo;
    while k < hi {
        if t[k as usize] < 128 || t[k as usize] >= 192 {
            units += 1;
        }
        if t[k as usize] >= 240 {
            units += 1;
        }
        k += 1;
    }
    units
}

// { type, base64, line: `${type} ${base64}` }
fn key_record(b64: &str, code: i64, type_len: i64) -> SshPublicKey {
    let mut line = String::with_capacity(type_len as usize + 1 + b64.len());
    line = push_key_type(line, code);
    line.push_str(" ");
    line.push_str(b64);
    SshPublicKey { key_type: code, base64: String::from(b64), line }
}

fn parse_ssh_public_key(text: &str) -> Option<SshPublicKey> {
    let t = text.as_bytes();
    let mut lo: i64 = 0;
    let mut hi: i64 = t.len() as i64;
    while lo < hi && is_space(t[lo as usize]) {
        lo += 1;
    }
    while hi > lo && is_space(t[(hi - 1) as usize]) {
        hi -= 1;
    }
    if hi == lo || utf16_len(t, lo, hi) > 8192 {
        return None;
    }
    let mut k: i64 = lo;
    while k < hi {
        if t[k as usize] == 13 || t[k as usize] == 10 || t[k as usize] == 0 {
            return None;
        }
        k += 1;
    }
    // parts[0], parts[1] of trimmed.split(/\s+/)
    let mut e0: i64 = lo;
    while e0 < hi && !is_space(t[e0 as usize]) {
        e0 += 1;
    }
    let mut s1: i64 = e0;
    while s1 < hi && is_space(t[s1 as usize]) {
        s1 += 1;
    }
    let mut e1: i64 = s1;
    while e1 < hi && !is_space(t[e1 as usize]) {
        e1 += 1;
    }
    let code = key_type_in(t, lo, e0);
    if code < 0 || e1 == s1 || e1 - s1 > 8000 || !base64_ok(t, s1, e1) || (e1 - s1) % 4 != 0 {
        return None;
    }
    if !has_key_prefix(t, s1, e1, code) {
        return None;
    }
    Some(key_record(&text[s1 as usize..e1 as usize], code, e0 - lo))
}

// a String field lent as text (R-6d-3b): string_push_str takes only `str` places
fn push_text(mut s: String, x: &str) -> String {
    s.push_str(x);
    s
}

// ---------------------------------------------------------------- parts of a trimmed line (`split(/\s+/)`)
// the end of the part that starts at `from` (no space in t[from..result])
fn part_end(t: &[u8], from: i64, hi: i64) -> i64 {
    let mut k = from;
    while k < hi && !is_space(t[k as usize]) {
        k += 1;
    }
    k
}

// the end of the space run that starts at `from`
fn space_end(t: &[u8], from: i64, hi: i64) -> i64 {
    let mut k = from;
    while k < hi && is_space(t[k as usize]) {
        k += 1;
    }
    k
}

// t[lo..hi] === w
fn same(t: &[u8], lo: i64, hi: i64, w: &[u8]) -> bool {
    hi - lo == w.len() as i64 && &t[lo as usize..hi as usize] == w
}

// ---------------------------------------------------------------- parseKeyscanOutput (ssh-connect.ts l105-113)
// parseSshPublicKey(`${parts[1]} ${parts[2]}`) with parts[1] === 'ssh-ed25519'
fn keyscan_key(part: &str) -> Option<SshPublicKey> {
    let mut s = String::with_capacity(12 + part.len());
    s.push_str("ssh-ed25519 ");
    s.push_str(part);
    parse_ssh_public_key(&s)
}

// The lines split at `\n`: the `\r` of `\r?\n` is the trim's. The first line whose parts[1] is ssh-ed25519 decides, also
// when its key does not parse.
fn parse_keyscan_output(output: &str) -> Option<SshPublicKey> {
    let t = output.as_bytes();
    let n = t.len() as i64;
    let mut start: i64 = 0;
    while start <= n {
        let mut end = start;
        while end < n && t[end as usize] != 10 {
            end += 1;
        }
        let mut lo = start;
        let mut hi = end;
        while lo < hi && is_space(t[lo as usize]) {
            lo += 1;
        }
        while hi > lo && is_space(t[(hi - 1) as usize]) {
            hi -= 1;
        }
        if hi > lo && t[lo as usize] != 35 {
            let s1 = space_end(t, part_end(t, lo, hi), hi);
            let e1 = part_end(t, s1, hi);
            let s2 = space_end(t, e1, hi);
            if s2 < hi && same(t, s1, e1, b"ssh-ed25519") {
                let e2 = part_end(t, s2, hi);
                return keyscan_key(&output[s2 as usize..e2 as usize]);
            }
        }
        start = end + 1;
    }
    None
}

// keyscan driver: `type|base64|line` (the shape of sshline's parse_test)
pub fn keyscan_test(output: &str) -> Option<String> {
    match parse_keyscan_output(output) {
        Some(key) => {
            let mut s = String::with_capacity(2 * key.line.len() + 1);
            s = push_key_type(s, key.key_type);
            s.push_str("|");
            s = push_text(s, &key.base64);
            s.push_str("|");
            s = push_text(s, &key.line);
            Some(s)
        }
        None => None,
    }
}

// ---------------------------------------------------------------- knownHostsHas (ssh-connect.ts l125-129)
// route.port === 22 ? route.host : `[${route.host}]:${route.port}`
pub fn known_hosts_pattern(host: &str, port: i64) -> String {
    if port == 22 {
        return String::from(host);
    }
    let mut s = String::with_capacity(host.len() + 23);
    s.push_str("[");
    s.push_str(host);
    s.push_str("]:");
    write!(s, "{}", port).unwrap();
    s
}

// parts[0].split(',').includes(pattern) on t[lo..hi]
fn host_listed(t: &[u8], lo: i64, hi: i64, pattern: &[u8]) -> bool {
    let mut a = lo;
    let mut k = lo;
    while k <= hi {
        if k == hi || t[k as usize] == 44 {
            if same(t, a, k, pattern) {
                return true;
            }
            a = k + 1;
        }
        k += 1;
    }
    false
}

// one line of the some(): trim, split(/\s+/), parts.length >= 3, the host list, parts[1] === key.type, parts[2] === key.base64
pub fn known_line_match(line: &str, pattern: &str, key_type: &str, b64: &str) -> bool {
    let t = line.as_bytes();
    let mut lo: i64 = 0;
    let mut hi = t.len() as i64;
    while lo < hi && is_space(t[lo as usize]) {
        lo += 1;
    }
    while hi > lo && is_space(t[(hi - 1) as usize]) {
        hi -= 1;
    }
    let e0 = part_end(t, lo, hi);
    let s1 = space_end(t, e0, hi);
    let e1 = part_end(t, s1, hi);
    let s2 = space_end(t, e1, hi);
    if s2 >= hi {
        return false;
    }
    let e2 = part_end(t, s2, hi);
    host_listed(t, lo, e0, pattern.as_bytes()) && same(t, s1, e1, key_type.as_bytes()) && same(t, s2, e2, b64.as_bytes())
}

// text.split(/\r?\n/).some(...) on the read file (readFile stays on the host)
pub fn known_text_has(text: &str, pattern: &str, key_type: &str, b64: &str) -> bool {
    let t = text.as_bytes();
    let n = t.len() as i64;
    let mut start: i64 = 0;
    while start <= n {
        let mut end = start;
        while end < n && t[end as usize] != 10 {
            end += 1;
        }
        if known_line_match(&text[start as usize..end as usize], pattern, key_type, b64) {
            return true;
        }
        start = end + 1;
    }
    false
}

// ---------------------------------------------------------------- UUID (l145) and the planOf checks (l151, l157, l159)
pub fn is_hex(b: u8) -> bool { (b >= 48 && b <= 57) || (b >= 97 && b <= 102) || (b >= 65 && b <= 70) }

// /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i (no `u`: ASCII fold only)
pub fn uuid_ok(text: &str) -> bool {
    let t = text.as_bytes();
    if t.len() != 36 {
        return false;
    }
    let mut k: i64 = 0;
    while k < 36 {
        let b = t[k as usize];
        if k == 8 || k == 13 || k == 18 || k == 23 {
            if b != 45 {
                return false;
            }
        } else if !is_hex(b) {
            return false;
        }
        k += 1;
    }
    true
}

fn lower(b: u8) -> u8 { if b >= 65 && b <= 90 { b + 32 } else { b } }

// t starts with w under the ASCII fold (`/i` without `u`)
fn fold_prefix(t: &[u8], w: &[u8]) -> bool {
    let mut k: i64 = 0;
    while k < w.len() as i64 {
        if lower(t[k as usize]) != w[k as usize] {
            return false;
        }
        k += 1;
    }
    true
}

// /^lair:\/\/pair\?/i on the trimmed link (the trim stays on the host)
pub fn pair_link_ok(text: &str) -> bool {
    text.len() >= 12 && fold_prefix(text.as_bytes(), b"lair://pair?")
}

// /^[0-9A-Z]{10}$/ on the normalized code (normalizePairCode stays on the host)
pub fn pair_code_ok(code: &str) -> bool {
    let t = code.as_bytes();
    if t.len() != 10 {
        return false;
    }
    let mut k: i64 = 0;
    while k < 10 {
        let b = t[k as usize];
        if !((b >= 48 && b <= 57) || (b >= 65 && b <= 90)) {
            return false;
        }
        k += 1;
    }
    true
}

// SSH_FORBIDDEN_REMOTE_PORT (ssh-route.ts l12)
pub fn ssh_forbidden_remote_port() -> i64 { 47881 }

// externalPort === SSH_FORBIDDEN_REMOTE_PORT || externalPort === tailscalePort (tailscalePort null: has_tailscale false)
pub fn forbidden_remote_port(port: i64, has_tailscale: bool, tailscale: i64) -> bool {
    port == ssh_forbidden_remote_port() || (has_tailscale && port == tailscale)
}

// ---------------------------------------------------------------- xprop parse (x11-window-state.ts l17-22)
// the first index >= from of lit in t, or -1
fn find_lit(t: &[u8], from: i64, lit: &[u8]) -> i64 {
    let n = t.len() as i64;
    let m = lit.len() as i64;
    let mut at = from;
    while at + m <= n {
        if same(t, at, at + m, lit) {
            return at;
        }
        at += 1;
    }
    -1
}

// /_NET_WM_PID\(CARDINAL\) = (\d+)/: the start of the first match's digits, or -1
fn pid_at(t: &[u8]) -> i64 {
    let n = t.len() as i64;
    let mut from: i64 = 0;
    while from <= n {
        let at = find_lit(t, from, b"_NET_WM_PID(CARDINAL) = ");
        if at < 0 {
            return -1;
        }
        if at + 24 < n && is_digit(t[(at + 24) as usize]) {
            return at + 24;
        }
        from = at + 1;
    }
    -1
}

// the \d+ run from lo
fn digit_end(t: &[u8], lo: i64) -> i64 {
    let mut k = lo;
    while k < t.len() as i64 && is_digit(t[k as usize]) {
        k += 1;
    }
    k
}

// t[lo..hi] === String(pid): no sign, no leading zero, the digits of pid
fn pid_same(t: &[u8], lo: i64, hi: i64, pid: i64) -> bool {
    if pid < 0 || (hi - lo > 1 && t[lo as usize] == 48) {
        return false;
    }
    let mut v = pid;
    let mut k = hi;
    while k > lo {
        if v % 10 != t[(k - 1) as usize] as i64 - 48 {
            return false;
        }
        v /= 10;
        k -= 1;
    }
    v == 0
}

// /_NET_WM_STATE\(ATOM\) = ([^\n]*)/: the start of the first match's value, or -1
fn state_at(t: &[u8]) -> i64 {
    let at = find_lit(t, 0, b"_NET_WM_STATE(ATOM) = ");
    if at < 0 {
        return -1;
    }
    at + 22
}

// the end of the line from lo ([^\n]*)
fn line_end(t: &[u8], lo: i64) -> i64 {
    let mut k = lo;
    while k < t.len() as i64 && t[k as usize] != 10 {
        k += 1;
    }
    k
}

// /_NET_WM_STATE:\s+not found\./
fn state_not_found(t: &[u8]) -> bool {
    let n = t.len() as i64;
    let mut from: i64 = 0;
    while from <= n {
        let at = find_lit(t, from, b"_NET_WM_STATE:");
        if at < 0 {
            return false;
        }
        let k = space_end(t, at + 14, n);
        if k > at + 14 && k + 10 <= n && same(t, k, k + 10, b"not found.") {
            return true;
        }
        from = at + 1;
    }
    false
}

// state 0 read / 1 mismatch / 2 failed ('unparsed _NET_WM_STATE'); `process.pid` is the parameter
pub fn xprop_verdict(stdout: &str, pid: i64) -> i64 {
    let t = stdout.as_bytes();
    let d = pid_at(t);
    if d < 0 || !pid_same(t, d, digit_end(t, d), pid) {
        return 1;
    }
    if state_at(t) < 0 && !state_not_found(t) {
        return 2;
    }
    0
}

// atoms.split(/,\s*/).includes('_NET_WM_STATE_FULLSCREEN') on t[lo..hi]
fn has_fullscreen(t: &[u8], lo: i64, hi: i64) -> bool {
    let mut a = lo;
    let mut k = lo;
    while k < hi {
        if t[k as usize] == 44 {
            if same(t, a, k, b"_NET_WM_STATE_FULLSCREEN") {
                return true;
            }
            a = space_end(t, k + 1, hi);
            k = a;
        } else {
            k += 1;
        }
    }
    same(t, a, hi, b"_NET_WM_STATE_FULLSCREEN")
}

// stateLine?.[1]?.trim() ?? '' as t[lo..hi]: the start after the leading spaces (0 with no state line)
fn atoms_lo(t: &[u8]) -> i64 {
    let s = state_at(t);
    if s < 0 {
        return 0;
    }
    space_end(t, s, line_end(t, s))
}

// the end before the trailing spaces (lo with no state line)
fn atoms_hi(t: &[u8], lo: i64) -> i64 {
    if state_at(t) < 0 {
        return lo;
    }
    let mut hi = line_end(t, lo);
    while hi > lo && is_space(t[(hi - 1) as usize]) {
        hi -= 1;
    }
    hi
}

pub fn xprop_fullscreen(stdout: &str) -> bool {
    let t = stdout.as_bytes();
    let lo = atoms_lo(t);
    has_fullscreen(t, lo, atoms_hi(t, lo))
}

pub fn xprop_atoms(stdout: &str) -> String {
    let t = stdout.as_bytes();
    let lo = atoms_lo(t);
    let hi = atoms_hi(t, lo);
    String::from(&stdout[lo as usize..hi as usize])
}
