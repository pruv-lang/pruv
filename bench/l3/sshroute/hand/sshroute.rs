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
pub fn ssh_forbidden_remote_port() -> i64 { 47881 }

// externalPort === SSH_FORBIDDEN_REMOTE_PORT || externalPort === tailscalePort (tailscalePort null: has_tailscale false)
pub fn forbidden_remote_port(port: i64, has_tailscale: bool, tailscale: i64) -> bool {
    port == ssh_forbidden_remote_port() || (has_tailscale && port == tailscale)
}


pub fn is_valid_ssh_user(text: &str) -> bool {
    !text.is_empty() && text.len() <= 64 && !text.starts_with('-')
        && text.split(' ').all(|word| !word.is_empty() && word.bytes().all(id_byte))
}
fn id_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')
}
pub fn is_valid_device_id(text: &str) -> bool {
    !text.is_empty() && text.len() <= 128 && text.bytes().all(id_byte)
}
pub fn parse_port(text: &str) -> Option<i64> {
    if text.is_empty() || text.len() > 5 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|&p| is_valid_ssh_port(p))
}
fn valid_route(user: &str, host: &str, port: i64) -> bool {
    is_valid_ssh_user(user) && is_valid_ssh_host(host) && is_valid_ssh_port(port)
}
pub fn format_ssh_route(user: &str, host: &str, port: i64) -> Option<String> {
    if !valid_route(user, host, port) { return None; }
    Some(if port == 22 { format!("{user}@{host}") } else { format!("{user}@{host}:{port}") })
}
pub struct RouteOut { pub found: bool, pub user: String, pub host: String, pub port: i64 }
pub struct SshRoute { pub user: String, pub host: String, pub port: usize }
fn route_parts(text: &str) -> Option<(&str, &str, i64)> {
    let (user, address) = text.split_once('@')?;
    let (host, port) = match address.rsplit_once(':') {
        Some((host, port)) => (host, parse_port(port)?),
        None => (address, 22),
    };
    valid_route(user, host, port).then_some((user, host, port))
}
pub fn parse_ssh_route(text: &str) -> RouteOut {
    match route_parts(text) {
        Some((user, host, port)) => RouteOut { found: true, user: user.into(), host: host.into(), port },
        None => RouteOut { found: false, user: String::new(), host: String::new(), port: 22 },
    }
}
pub fn parse_ssh_link(routes: &[String]) -> Vec<SshRoute> {
    let mut out: Vec<SshRoute> = Vec::new();
    for text in routes {
        if out.len() == 8 { break; }
        if let Some((user, host, port)) = route_parts(text) {
            if out.iter().any(|r| r.user == user && r.host == host && r.port == port as usize) {
                continue;
            }
            out.push(SshRoute { user: user.into(), host: host.into(), port: port as usize });
        }
    }
    out
}
pub fn link_host_key(key: &str) -> Option<String> {
    parse_ssh_public_key(key).map(|key| key.line)
}
fn link_route_slot(index: usize) -> bool { index < 8 }

pub struct LinkRoute { pub user: String, pub host: String, pub port: i64 }
pub enum PairKind { Route, Key, External, Tailscale }
pub struct LinkPair { pub kind: PairKind, pub value: String }

pub fn build_ssh_link_pairs(routes: &[LinkRoute], key: &str, external: Option<i64>, tailscale: Option<i64>) -> Vec<LinkPair> {
    let mut out = Vec::new();
    for (i, route) in routes.iter().enumerate() {
        if !link_route_slot(i) { break; }
        if let Some(value) = format_ssh_route(&route.user, &route.host, route.port) {
            out.push(LinkPair { kind: PairKind::Route, value });
        }
    }
    if let Some(value) = link_host_key(key) {
        out.push(LinkPair { kind: PairKind::Key, value });
    }
    if let Some(port) = external.filter(|&port| is_valid_ssh_port(port)) {
        out.push(LinkPair { kind: PairKind::External, value: port.to_string() });
    }
    if let Some(port) = tailscale.filter(|&port| is_valid_ssh_port(port)) {
        out.push(LinkPair { kind: PairKind::Tailscale, value: port.to_string() });
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub enum ArgsVerdict { Good, Invalid, Forbidden }
#[derive(Clone, Copy)]
pub struct Ports {
    pub port: i64, pub local_port: i64, pub remote_port: i64, pub tailscale_port: Option<i64>,
    pub batch: bool, pub password: bool,
}
fn valid_path(path: &str) -> bool {
    !path.is_empty() && path.encode_utf16().count() <= 1024 &&
        !path.bytes().any(|b| matches!(b, b'"' | b'%' | 0 | b'\r' | b'\n'))
}
pub fn quote_option_path(path: &str) -> Option<String> {
    if !valid_path(path) { return None; }
    let bytes = path.as_bytes();
    let windows = (bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() &&
        bytes[1] == b':' && matches!(bytes[2], b'/' | b'\\')) || path.starts_with("\\\\");
    let mut result = String::from("\"");
    for ch in path.chars() {
        result.push(if windows && ch == '\\' { '/' } else { ch });
    }
    result.push('"');
    Some(result)
}
fn connection_valid(user: &str, host: &str, identity: &str, known: &str, port: i64) -> bool {
    valid_route(user, host, port) && valid_path(identity) && valid_path(known)
}
fn yes_no(value: bool) -> &'static str { if value { "yes" } else { "no" } }
fn connect_options(args: &mut Vec<String>, identity: &str, known: &str, batch: bool, password: bool) {
    args.extend(["-F".into(), "none".into()]);
    let options = [
        format!("BatchMode={}", yes_no(batch)),
        "ExitOnForwardFailure=yes".into(), "ServerAliveInterval=15".into(),
        "ServerAliveCountMax=3".into(), "IdentitiesOnly=yes".into(),
        format!("IdentityFile={}", quote_option_path(identity).unwrap()),
        format!("UserKnownHostsFile={}", quote_option_path(known).unwrap()),
        "StrictHostKeyChecking=yes".into(),
        format!("PasswordAuthentication={}", yes_no(password)),
        "KbdInteractiveAuthentication=no".into(), "NumberOfPasswordPrompts=1".into(),
        "ConnectTimeout=10".into(),
    ];
    for option in options { args.extend(["-o".into(), option]); }
}
pub fn tunnel_verdict(user: &str, host: &str, identity: &str, known: &str, ports: Ports) -> ArgsVerdict {
    if !is_valid_ssh_port(ports.local_port) || !is_valid_ssh_port(ports.remote_port) {
        return ArgsVerdict::Invalid;
    }
    if forbidden_remote_port(ports.remote_port, ports.tailscale_port.is_some(), ports.tailscale_port.unwrap_or_default()) {
        return ArgsVerdict::Forbidden;
    }
    if connection_valid(user, host, identity, known, ports.port) { ArgsVerdict::Good } else { ArgsVerdict::Invalid }
}
pub fn build_tunnel_args(user: &str, host: &str, identity: &str, known: &str, ports: Ports) -> Vec<String> {
    if !matches!(tunnel_verdict(user, host, identity, known, ports), ArgsVerdict::Good) { return Vec::new(); }
    let mut args = vec!["-N".into()];
    connect_options(&mut args, identity, known, ports.batch, ports.password);
    args.extend(["-L".into(), format!("127.0.0.1:{}:127.0.0.1:{}", ports.local_port, ports.remote_port),
        "-p".into(), ports.port.to_string(), format!("{user}@{host}")]);
    args
}
pub fn build_command_args(user: &str, host: &str, identity: &str, known: &str, port: i64, batch: bool, password: bool, command: &str) -> Vec<String> {
    if command.is_empty() || !connection_valid(user, host, identity, known, port) { return Vec::new(); }
    let mut args = vec!["-T".into()];
    connect_options(&mut args, identity, known, batch, password);
    args.extend(["-p".into(), port.to_string(), format!("{user}@{host}"), command.into()]);
    args
}
pub fn exit_command_for(win32: bool) -> &'static str { if win32 { "cmd /c exit 0" } else { "exit 0" } }
fn js_space(ch: char) -> bool { matches!(ch, '\u{0009}'..='\u{000d}' | ' ' | '\u{00a0}' | '\u{1680}' |
    '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}') }
pub fn sanitize_device_name(name: &str) -> String {
    let cleaned: String = name.chars().filter_map(|ch| {
        if js_space(ch) { Some('_') } else if ch < ' ' || ch == '\x7f' { None } else { Some(ch) }
    }).take(64).collect();
    if cleaned.is_empty() { "device".into() } else { cleaned }
}
pub fn build_authorized_key_line(public_key: &str, device_id: &str, device_name: &str, permit_port: i64, win32: bool) -> Option<String> {
    let key = parse_ssh_public_key(public_key)?;
    if !is_valid_device_id(device_id) || !is_valid_ssh_port(permit_port) || forbidden_remote_port(permit_port, false, 0) { return None; }
    Some(format!("restrict,port-forwarding,permitopen=\"127.0.0.1:{permit_port}\",command=\"{}\" {} lair-device:{device_id} {}",
        exit_command_for(win32), key.line, sanitize_device_name(device_name)))
}
pub fn split_outside_quotes(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut start = 0;
    let mut quoted = false;
    let mut i = 0;
    let bytes = line.as_bytes();
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if bytes.get(i + 1) == Some(&b'"') => { i += 2; continue; }
            b'"' => quoted = !quoted,
            b' ' | b'\t' if !quoted => {
                if i > start { tokens.push(line[start..i].into()); }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if start < line.len() { tokens.push(line[start..].into()); }
    tokens
}
#[derive(Clone, Copy, Debug)]
pub enum KeyType { Ed25519, Ecdsa, Rsa }
pub struct KeyEntry { pub id: String, pub name: String, pub key_type: KeyType, pub fingerprint_input: String }
fn parse_authorized_line(line: &str) -> Option<KeyEntry> {
    let line = line.trim_matches(js_space);
    if line.is_empty() || line.starts_with('#') { return None; }
    let tokens = split_outside_quotes(line);
    for (i, pair) in tokens.windows(2).enumerate() {
        let key_type = match pair[0].as_str() {
            "ssh-ed25519" => KeyType::Ed25519, "ecdsa-sha2-nistp256" => KeyType::Ecdsa,
            "ssh-rsa" => KeyType::Rsa, _ => continue,
        };
        if !base64_ok(pair[1].as_bytes(), 0, pair[1].len() as i64) { continue; }
        let id = tokens.get(i + 2)?.strip_prefix("lair-device:")?;
        if !is_valid_device_id(id) { return None; }
        return Some(KeyEntry { id: id.into(), name: tokens[i+3..].join(" "), key_type, fingerprint_input: pair[1].clone() });
    }
    None
}
pub fn parse_authorized_key_lines(text: &str) -> Vec<KeyEntry> {
    text.split('\n').filter_map(parse_authorized_line).collect()
}
fn should_remove(line: &str, device_id: &str) -> bool {
    parse_authorized_line(line).is_some_and(|entry| entry.id == device_id)
}
pub fn removed_text(text: &str, device_id: &str) -> String {
    if !is_valid_device_id(device_id) { return text.into(); }
    let mut result = String::new();
    let mut first = true;
    for line in text.split('\n').filter(|line| !should_remove(line, device_id)) {
        if !first { result.push('\n'); }
        result.push_str(line);
        first = false;
    }
    result
}
pub fn removed_count(text: &str, device_id: &str) -> usize {
    if !is_valid_device_id(device_id) { return 0; }
    text.split('\n').filter(|line| should_remove(line, device_id)).count()
}
#[derive(Debug)]
pub enum OsState { On, Off, Unknown }
#[derive(Debug)]
pub enum Failure { Auth, HostKey, Refused, Timeout, Forward, Negotiate, Other }
#[derive(Debug)]
pub enum Fw { Good, Blocked, Unknown }
#[derive(Default)]
pub struct Units { pub ssh_socket: bool, pub ssh_service: bool, pub sshd_service: bool }
#[derive(Default, Clone, Copy)]
pub struct Kinds { pub public: bool, pub private: bool, pub domain: bool }
pub struct Conn { pub internet: bool, pub category: String }
pub struct FwProfile { pub name: String, pub enabled_false: bool }
pub fn parse_systemctl_is_active(output: &str) -> OsState {
    let mut off = false;
    for word in output.split('\n').map(|line| line.trim_matches(js_space)) {
        match word {
            "active" => return OsState::On,
            "inactive" | "failed" | "activating" | "deactivating" => off = true,
            _ => {}
        }
    }
    if off { OsState::Off } else { OsState::Unknown }
}
pub fn parse_systemd_units(output: &str) -> Units {
    let mut units = Units::default();
    for line in output.split('\n') {
        match line.trim_start_matches(js_space).split(js_space).next() {
            Some("ssh.socket") => units.ssh_socket = true,
            Some("ssh.service") => units.ssh_service = true,
            Some("sshd.service") => units.sshd_service = true,
            _ => {}
        }
    }
    units
}
pub fn parse_launchctl(code: Option<i64>) -> OsState {
    match code { Some(0) => OsState::On, Some(113) => OsState::Off, _ => OsState::Unknown }
}
fn contains_ci(text: &str, needle: &str) -> bool {
    text.as_bytes().windows(needle.len()).any(|part| part.eq_ignore_ascii_case(needle.as_bytes()))
}
pub fn classify_ssh_failure(stderr: &str) -> Failure {
    let has = |needle| contains_ci(stderr, needle);
    if has("Host key verification failed") || has("REMOTE HOST IDENTIFICATION HAS CHANGED") { Failure::HostKey }
    else if has("forwarding failed") || has("Address already in use") || has("open failed") || has("cannot listen to port") || has("Could not request local forwarding") { Failure::Forward }
    else if has("Permission denied") || has("Too many authentication failures") { Failure::Auth }
    else if has("Connection refused") { Failure::Refused }
    else if has("Unable to negotiate") || has("no matching key exchange") || has("no matching host key type") ||
        has("no matching cipher") || has("no matching MAC") || has("kex_exchange_identification") ||
        has("Connection closed by") || has("Connection reset by") { Failure::Negotiate }
    else if has("timed out") || has("timeout") { Failure::Timeout }
    else { Failure::Other }
}
pub fn firewall_kinds(conns: &[Conn]) -> Kinds {
    let mut result = Kinds::default();
    let internet = conns.iter().any(|c| c.internet);
    for conn in conns.iter().filter(|c| !internet || c.internet) {
        result.public |= conn.category.eq_ignore_ascii_case("public");
        result.private |= conn.category.eq_ignore_ascii_case("private");
        result.domain |= conn.category.eq_ignore_ascii_case("domainauthenticated");
    }
    result
}
fn blocks(kind: &str, rule_on: bool, rule_profile: &str, profiles: &[FwProfile]) -> bool {
    if profiles.iter().find(|p| p.name.eq_ignore_ascii_case(kind)).is_some_and(|p| p.enabled_false) { return false; }
    !(rule_on && rule_profile.split(|ch| ch == ',' || js_space(ch)).any(|name|
        name.eq_ignore_ascii_case("any") || name.eq_ignore_ascii_case(kind)))
}
pub fn firewall_blocked(kinds: Kinds, rule_on: bool, rule_profile: &str, profiles: &[FwProfile]) -> Kinds {
    Kinds { public: kinds.public && blocks("public", rule_on, rule_profile, profiles),
        private: kinds.private && blocks("private", rule_on, rule_profile, profiles),
        domain: kinds.domain && blocks("domain", rule_on, rule_profile, profiles) }
}
pub fn firewall_verdict(kinds: Kinds, blocked: Kinds, rule_error: bool, firewall_unread: bool) -> Fw {
    if !(kinds.public || kinds.private || kinds.domain) { Fw::Unknown }
    else if !(blocked.public || blocked.private || blocked.domain) { Fw::Good }
    else if rule_error || firewall_unread { Fw::Unknown }
    else { Fw::Blocked }
}
