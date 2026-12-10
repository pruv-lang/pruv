// LMAP-Q hand Rust (written first), re-ported by LMAP-ADG: Lair dc75b4738 remote/ssh-route.ts buildKnownHostsLine and
// its checks, and desktop/remote-routes/ssh-server.ts pickPackageManager / buildLinuxEnableCommand. The regexes are
// byte loops. README.md has the structure table.
#![allow(dead_code)]
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SshKeyType { Ed25519, EcdsaNistp256, Rsa }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PackageManager { AptGet, Dnf, Zypper, Pacman }

// ---------------------------------------------------------------- byte classes
fn is_digit(b: u8) -> bool { b >= 48 && b <= 57 }
fn is_alnum(b: u8) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
// ASCII `\s` / trim set (KD-1: JS adds the Unicode spaces)
fn is_space(b: u8) -> bool { b == 32 || (b >= 9 && b <= 13) }

// ---------------------------------------------------------------- key type table (KEY_PREFIX)
// isKeyType on t[lo..hi]
fn key_type_in(t: &[u8], lo: usize, hi: usize) -> Option<SshKeyType> {
    if hi - lo == 11 && &t[lo..lo + 11] == b"ssh-ed25519" {
        return Some(SshKeyType::Ed25519);
    }
    if hi - lo == 19 && &t[lo..lo + 19] == b"ecdsa-sha2-nistp256" {
        return Some(SshKeyType::EcdsaNistp256);
    }
    if hi - lo == 7 && &t[lo..lo + 7] == b"ssh-rsa" {
        return Some(SshKeyType::Rsa);
    }
    None
}

pub fn key_type_of(value: &str) -> Option<SshKeyType> {
    key_type_in(value.as_bytes(), 0, value.len())
}

// base64.startsWith(KEY_PREFIX[type]) on t[lo..hi]
fn has_key_prefix(t: &[u8], lo: usize, hi: usize, kind: SshKeyType) -> bool {
    match kind {
        SshKeyType::Ed25519 => hi - lo >= 20 && &t[lo..lo + 20] == b"AAAAC3NzaC1lZDI1NTE5",
        SshKeyType::EcdsaNistp256 => hi - lo >= 31 && &t[lo..lo + 31] == b"AAAAE2VjZHNhLXNoYTItbmlzdHAyNTY",
        SshKeyType::Rsa => hi - lo >= 15 && &t[lo..lo + 15] == b"AAAAB3NzaC1yc2E",
    }
}

fn push_key_type(mut s: String, kind: SshKeyType) -> String {
    match kind {
        SshKeyType::Ed25519 => s.push_str("ssh-ed25519"),
        SshKeyType::EcdsaNistp256 => s.push_str("ecdsa-sha2-nistp256"),
        SshKeyType::Rsa => s.push_str("ssh-rsa"),
    }
    s
}

// ---------------------------------------------------------------- isTailscaleAddress
// /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/ then a == 100 && 64 <= b <= 127
pub fn is_tailscale_address(host: &str) -> bool {
    let h = host.as_bytes();
    let n = h.len();
    let mut i: usize = 0;
    let mut part: usize = 0;
    let mut a: usize = 0;
    let mut b: usize = 0;
    // the whole match is 7..15 bytes and a == 100 means it starts `100.`
    if n < 7 || n > 15 || h[0] != 49 || h[1] != 48 || h[2] != 48 || h[3] != 46 {
        return false;
    }
    while part < 4 {
        let start = i;
        let mut v: usize = 0;
        while i < n && i - start < 3 && is_digit(h[i]) {
            v = v * 10 + (h[i] - 48) as usize;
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
            if i >= n || h[i] != 46 {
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
    let n = h.len();
    let mut i: usize = 0;
    let mut part: usize = 0;
    // four parts of 1..3 digits and three dots
    if n < 7 || n > 15 {
        return false;
    }
    while part < 4 {
        let start = i;
        let mut v: usize = 0;
        while i < n && h[i] != 46 {
            if i - start >= 3 || !is_digit(h[i]) {
                return false;
            }
            v = v * 10 + (h[i] - 48) as usize;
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
fn host_label(h: &[u8], lo: usize, hi: usize) -> bool {
    if hi - lo < 1 || hi - lo > 63 {
        return false;
    }
    if !is_alnum(h[lo]) || !is_alnum(h[hi - 1]) {
        return false;
    }
    let mut k = lo + 1;
    while k < hi - 1 {
        if !is_alnum(h[k]) && h[k] != 45 {
            return false;
        }
        k += 1;
    }
    true
}

pub fn is_valid_ssh_host(value: &str) -> bool {
    let h = value.as_bytes();
    let n = h.len();
    if n == 0 || n > 253 {
        return false;
    }
    // /^[\d.]+$/
    let mut k: usize = 0;
    while k < n && (is_digit(h[k]) || h[k] == 46) {
        k += 1;
    }
    if k == n {
        return is_ipv4(value);
    }
    // value.split('.').every(label => HOST_LABEL.test(label))
    let mut lo: usize = 0;
    let mut i: usize = 0;
    while i < n {
        if h[i] == 46 {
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
    pub key_type: SshKeyType,
    pub base64: String,
    pub line: String,
}

// BASE64 /^[A-Za-z0-9+/]+={0,2}$/ on t[lo..hi]
fn base64_ok(t: &[u8], lo: usize, hi: usize) -> bool {
    let mut i = lo;
    while i < hi && (is_alnum(t[i]) || t[i] == 43 || t[i] == 47) {
        i += 1;
    }
    if i == lo {
        return false;
    }
    let body = i;
    while i < hi && i - body < 2 && t[i] == 61 {
        i += 1;
    }
    i == hi
}

// JS `.length` of valid UTF-8 t[lo..hi]: one unit per lead byte, two for a 4-byte sequence.
fn utf16_len(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut units: usize = 0;
    let mut k = lo;
    while k < hi {
        if t[k] < 128 || t[k] >= 192 {
            units += 1;
        }
        if t[k] >= 240 {
            units += 1;
        }
        k += 1;
    }
    units
}

// { type, base64, line: `${type} ${base64}` }
fn key_record(b64: &str, kind: SshKeyType, type_len: usize) -> SshPublicKey {
    let mut line = String::with_capacity(type_len + 1 + b64.len());
    line = push_key_type(line, kind);
    line.push_str(" ");
    line.push_str(b64);
    SshPublicKey { key_type: kind, base64: String::from(b64), line }
}

pub fn parse_ssh_public_key(text: &str) -> Option<SshPublicKey> {
    let t = text.as_bytes();
    let mut lo: usize = 0;
    let mut hi: usize = t.len();
    while lo < hi && is_space(t[lo]) {
        lo += 1;
    }
    while hi > lo && is_space(t[hi - 1]) {
        hi -= 1;
    }
    if hi == lo || utf16_len(t, lo, hi) > 8192 {
        return None;
    }
    let mut k = lo;
    while k < hi {
        if t[k] == 13 || t[k] == 10 || t[k] == 0 {
            return None;
        }
        k += 1;
    }
    // parts[0], parts[1] of trimmed.split(/\s+/)
    let mut e0 = lo;
    while e0 < hi && !is_space(t[e0]) {
        e0 += 1;
    }
    let mut s1 = e0;
    while s1 < hi && is_space(t[s1]) {
        s1 += 1;
    }
    let mut e1 = s1;
    while e1 < hi && !is_space(t[e1]) {
        e1 += 1;
    }
    match key_type_in(t, lo, e0) {
        Some(kind) => {
            if e1 == s1 || e1 - s1 > 8000 || !base64_ok(t, s1, e1) || (e1 - s1) % 4 != 0 {
                return None;
            }
            if !has_key_prefix(t, s1, e1, kind) {
                return None;
            }
            Some(key_record(&text[s1..e1], kind, e0 - lo))
        }
        None => None,
    }
}

// a String field lent as text (R-6d-3b): string_push_str takes only `str` places
fn push_text(mut s: String, x: &str) -> String {
    s.push_str(x);
    s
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
    let n = id.len();
    let m = name.len();
    let mut at: usize = 0;
    while at + m <= n {
        let mut k: usize = 0;
        while k < m && id[at + k] == name[k] {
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
fn hint_hit(id: &[u8], manager: PackageManager) -> bool {
    match manager {
        PackageManager::AptGet => includes(id, b"debian") || includes(id, b"ubuntu"),
        PackageManager::Dnf => {
            includes(id, b"fedora") || includes(id, b"rhel") || includes(id, b"centos") || includes(id, b"rocky")
                || includes(id, b"almalinux")
        }
        PackageManager::Zypper => includes(id, b"suse") || includes(id, b"opensuse") || includes(id, b"sles"),
        PackageManager::Pacman => includes(id, b"arch") || includes(id, b"manjaro"),
    }
}

// osIds.some(id => ...)
fn hinted(os_ids: &Vec<String>, manager: PackageManager) -> bool {
    let mut i: usize = 0;
    while i < os_ids.len() {
        if hint_hit(os_ids[i].as_bytes(), manager) {
            return true;
        }
        i += 1;
    }
    false
}

fn has(available: &Vec<PackageManager>, manager: PackageManager) -> bool {
    let mut i: usize = 0;
    while i < available.len() {
        if available[i] == manager {
            return true;
        }
        i += 1;
    }
    false
}

// the hint table in its order (no array of enums in Pruv: LMAPPLAN136-G1), then available[0]
pub fn pick_package_manager(os_ids: &Vec<String>, available: &Vec<PackageManager>) -> Option<PackageManager> {
    if has(available, PackageManager::AptGet) && hinted(os_ids, PackageManager::AptGet) {
        return Some(PackageManager::AptGet);
    }
    if has(available, PackageManager::Dnf) && hinted(os_ids, PackageManager::Dnf) {
        return Some(PackageManager::Dnf);
    }
    if has(available, PackageManager::Zypper) && hinted(os_ids, PackageManager::Zypper) {
        return Some(PackageManager::Zypper);
    }
    if has(available, PackageManager::Pacman) && hinted(os_ids, PackageManager::Pacman) {
        return Some(PackageManager::Pacman);
    }
    if available.is_empty() {
        return None;
    }
    Some(available[0])
}

// ---------------------------------------------------------------- buildLinuxEnableCommand
// INSTALL_COMMANDS[manager]
fn push_install(mut s: String, manager: PackageManager) -> String {
    match manager {
        PackageManager::AptGet => s.push_str("sudo apt-get install -y openssh-server"),
        PackageManager::Dnf => s.push_str("sudo dnf install -y openssh-server"),
        PackageManager::Zypper => s.push_str("sudo zypper --non-interactive install openssh"),
        PackageManager::Pacman => s.push_str("sudo pacman -S --noconfirm openssh"),
    }
    s
}

// /^[A-Za-z0-9._@-]{1,64}$/ on b[0..end]
fn unit_name_ok(b: &[u8], end: usize) -> bool {
    if end == 0 || end > 64 {
        return false;
    }
    let mut k: usize = 0;
    while k < end {
        let c = b[k];
        if !is_alnum(c) && c != 46 && c != 95 && c != 64 && c != 45 {
            return false;
        }
        k += 1;
    }
    true
}

// `sudo systemctl enable --now ${name}`, after INSTALL_COMMANDS[manager] when not installed
fn enable_text(name: &str, manager: Option<PackageManager>, installed: bool) -> Option<String> {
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

pub fn build_linux_enable_command(manager: Option<PackageManager>, installed: bool, unit: &str) -> Option<String> {
    // unit.replace(/\.service$/, '')
    let mut end: usize = unit.len();
    if unit.len() >= 8 && &unit.as_bytes()[unit.len() - 8..] == b".service" {
        end -= 8;
    }
    if !unit_name_ok(unit.as_bytes(), end) {
        return None;
    }
    enable_text(&unit[..end], manager, installed)
}
