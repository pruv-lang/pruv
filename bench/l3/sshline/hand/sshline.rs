// LMAP-Q hand Rust (written first): Lair 657ef63e remote/ssh-route.ts buildKnownHostsLine and its checks, and
// desktop/remote-routes/ssh-server.ts pickPackageManager / buildLinuxEnableCommand. The regexes are byte loops.
// Key type and package manager are i64 codes (0 ssh-ed25519 / 1 ecdsa-sha2-nistp256 / 2 ssh-rsa;
// 0 apt-get / 1 dnf / 2 zypper / 3 pacman). README.md has the structure table.
#![allow(dead_code)]
use std::fmt::Write;

// ---------------------------------------------------------------- byte classes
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

pub fn key_type_of(value: &str) -> i64 {
    key_type_in(value.as_bytes(), 0, value.len() as i64)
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

// ---------------------------------------------------------------- isTailscaleAddress
// /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/ then a == 100 && 64 <= b <= 127
pub fn is_tailscale_address(host: &str) -> bool {
    let h = host.as_bytes();
    let n = h.len() as i64;
    let mut i: i64 = 0;
    let mut part: i64 = 0;
    let mut a: i64 = 0;
    let mut b: i64 = 0;
    // the whole match is 7..15 bytes and a == 100 means it starts `100.`
    if n < 7 || n > 15 || h[0] != 49 || h[1] != 48 || h[2] != 48 || h[3] != 46 {
        return false;
    }
    while part < 4 {
        let start = i;
        let mut v: i64 = 0;
        while i < n && i - start < 3 && is_digit(h[i as usize]) {
            v = v * 10 + (h[i as usize] as i64 - 48);
            i += 1;
        }
        if i == start {
            return false;
        }
        if part == 0 {
            a = v;
        }
        if part == 1 {
            b = v;
        }
        part += 1;
        if part < 4 {
            if i >= n || h[i as usize] != 46 {
                return false;
            }
            i += 1;
        }
    }
    if i != n {
        return false;
    }
    a == 100 && b >= 64 && b <= 127
}

// ---------------------------------------------------------------- isIpv4
// split('.') gives 4 parts, each /^\d{1,3}$/ and <= 255
pub fn is_ipv4(value: &str) -> bool {
    let h = value.as_bytes();
    let n = h.len() as i64;
    let mut i: i64 = 0;
    let mut part: i64 = 0;
    // four parts of 1..3 digits and three dots
    if n < 7 || n > 15 {
        return false;
    }
    while part < 4 {
        let start = i;
        let mut v: i64 = 0;
        while i < n && h[i as usize] != 46 {
            if i - start >= 3 || !is_digit(h[i as usize]) {
                return false;
            }
            v = v * 10 + (h[i as usize] as i64 - 48);
            i += 1;
        }
        if i == start || v > 255 {
            return false;
        }
        part += 1;
        if part < 4 {
            if i >= n {
                return false;
            }
            i += 1;
        }
    }
    i == n
}

// ---------------------------------------------------------------- isValidSshHost
// HOST_LABEL /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$/ on h[lo..hi]
fn host_label(h: &[u8], lo: i64, hi: i64) -> bool {
    if hi - lo < 1 || hi - lo > 63 {
        return false;
    }
    if !is_alnum(h[lo as usize]) || !is_alnum(h[(hi - 1) as usize]) {
        return false;
    }
    let mut k = lo + 1;
    while k < hi - 1 {
        if !is_alnum(h[k as usize]) && h[k as usize] != 45 {
            return false;
        }
        k += 1;
    }
    true
}

pub fn is_valid_ssh_host(value: &str) -> bool {
    let h = value.as_bytes();
    let n = h.len() as i64;
    if n == 0 || n > 253 {
        return false;
    }
    // /^[\d.]+$/
    let mut k: i64 = 0;
    while k < n && (is_digit(h[k as usize]) || h[k as usize] == 46) {
        k += 1;
    }
    if k == n {
        return is_ipv4(value);
    }
    // value.split('.').every(label => HOST_LABEL.test(label))
    let mut lo: i64 = 0;
    let mut i: i64 = 0;
    while i < n {
        if h[i as usize] == 46 {
            if !host_label(h, lo, i) {
                return false;
            }
            lo = i + 1;
        }
        i += 1;
    }
    host_label(h, lo, n)
}

// ---------------------------------------------------------------- isValidSshPort
pub fn is_valid_ssh_port(value: i64) -> bool { value >= 1 && value <= 65535 }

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

pub fn parse_ssh_public_key(text: &str) -> Option<SshPublicKey> {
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

// parse driver: `type|base64|line`
pub fn parse_test(text: &str) -> Option<String> {
    match parse_ssh_public_key(text) {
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

// ---------------------------------------------------------------- buildKnownHostsLine
pub fn build_known_hosts_line(host: &str, port: i64, host_key: &str) -> Option<String> {
    match parse_ssh_public_key(host_key) {
        Some(key) => {
            if !is_valid_ssh_host(host) || !is_valid_ssh_port(port) {
                return None;
            }
            let mut s = String::with_capacity(host.len() + key.line.len() + 9);
            if port == 22 {
                s.push_str(host);
            } else {
                s.push_str("[");
                s.push_str(host);
                s.push_str("]:");
                write!(s, "{}", port).unwrap();
            }
            s.push_str(" ");
            s = push_text(s, &key.line);
            Some(s)
        }
        None => None,
    }
}

// ---------------------------------------------------------------- pickPackageManager
// id.includes(name)
fn includes(id: &[u8], name: &[u8]) -> bool {
    let n = id.len() as i64;
    let m = name.len() as i64;
    let mut at: i64 = 0;
    while at + m <= n {
        let mut k: i64 = 0;
        while k < m && id[(at + k) as usize] == name[k as usize] {
            k += 1;
        }
        if k == m {
            return true;
        }
        at += 1;
    }
    false
}

// names.some(name => id.includes(name)) for the hint names of one manager
fn hint_hit(id: &[u8], manager: i64) -> bool {
    if manager == 0 {
        return includes(id, b"debian") || includes(id, b"ubuntu");
    }
    if manager == 1 {
        return includes(id, b"fedora") || includes(id, b"rhel") || includes(id, b"centos") || includes(id, b"rocky")
            || includes(id, b"almalinux");
    }
    if manager == 2 {
        return includes(id, b"suse") || includes(id, b"opensuse") || includes(id, b"sles");
    }
    includes(id, b"arch") || includes(id, b"manjaro")
}

// osIds.some(id => ...)
fn hinted(os_ids: &Vec<String>, manager: i64) -> bool {
    let mut i: usize = 0;
    while i < os_ids.len() {
        if hint_hit(os_ids[i].as_bytes(), manager) {
            return true;
        }
        i += 1;
    }
    false
}

fn has(available: &[i64], manager: i64) -> bool {
    let mut i: usize = 0;
    while i < available.len() {
        if available[i] == manager {
            return true;
        }
        i += 1;
    }
    false
}

pub fn pick_package_manager(os_ids: &Vec<String>, available: &[i64]) -> Option<i64> {
    let mut manager: i64 = 0;
    while manager < 4 {
        if has(available, manager) && hinted(os_ids, manager) {
            return Some(manager);
        }
        manager += 1;
    }
    if available.is_empty() {
        return None;
    }
    Some(available[0])
}

// ---------------------------------------------------------------- buildLinuxEnableCommand
// INSTALL_COMMANDS[manager]
fn push_install(mut s: String, manager: i64) -> String {
    if manager == 0 {
        s.push_str("sudo apt-get install -y openssh-server");
    } else if manager == 1 {
        s.push_str("sudo dnf install -y openssh-server");
    } else if manager == 2 {
        s.push_str("sudo zypper --non-interactive install openssh");
    } else {
        s.push_str("sudo pacman -S --noconfirm openssh");
    }
    s
}

// /^[A-Za-z0-9._@-]{1,64}$/ on b[0..end]
fn unit_name_ok(b: &[u8], end: i64) -> bool {
    if end == 0 || end > 64 {
        return false;
    }
    let mut k: i64 = 0;
    while k < end {
        let c = b[k as usize];
        if !is_alnum(c) && c != 46 && c != 95 && c != 64 && c != 45 {
            return false;
        }
        k += 1;
    }
    true
}

// `sudo systemctl enable --now ${name}`, after INSTALL_COMMANDS[manager] when not installed
fn enable_text(name: &str, manager: Option<i64>, installed: bool) -> Option<String> {
    if installed {
        let mut s = String::with_capacity(28 + name.len());
        s.push_str("sudo systemctl enable --now ");
        s.push_str(name);
        return Some(s);
    }
    match manager {
        Some(m) => {
            let mut s = String::with_capacity(52 + 28 + name.len());
            s = push_install(s, m);
            s.push_str(" && ");
            s.push_str("sudo systemctl enable --now ");
            s.push_str(name);
            Some(s)
        }
        None => None,
    }
}

pub fn build_linux_enable_command(manager: Option<i64>, installed: bool, unit: &str) -> Option<String> {
    // unit.replace(/\.service$/, '')
    let mut end: i64 = unit.len() as i64;
    if unit.len() >= 8 && &unit.as_bytes()[unit.len() - 8..] == b".service" {
        end -= 8;
    }
    if !unit_name_ok(unit.as_bytes(), end) {
        return None;
    }
    enable_text(&unit[..end as usize], manager, installed)
}
