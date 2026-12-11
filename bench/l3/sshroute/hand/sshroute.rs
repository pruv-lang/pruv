// LMAP-TE / LMAP-ADO hand Rust (written first): Lair dc75b4738 src/remote/ssh-route.ts. The regexes are byte loops.
// root.pruv follows this file function by function and type by type (run.py --only structure).
#![allow(dead_code)]
use std::fmt::Write;

pub const SSH_FORBIDDEN_REMOTE_PORT: i64 = 47881;
pub const MAX_ROUTES: i64 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyType { Ed25519, Ecdsa, Rsa }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform { Posix, Win32 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgsError { InvalidInput, ForbiddenRemotePort }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SshUnit { Socket, Service, Sshd }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetKind { Public, Private, Domain }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fw { Good, Blocked, Unknown }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsState { On, Off, Missing, Unknown }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure { Auth, HostKey, Refused, Timeout, Forward, Negotiate, Other }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairKind { Route, Key, External, Tailscale }

pub struct SshPublicKey { pub key_type: KeyType, pub base64: String, pub line: String }
pub struct SshRoute { pub user: String, pub host: String, pub port: usize }
pub struct SshLink { pub routes: Vec<SshRoute>, pub host_key: Option<SshPublicKey>, pub external_port: Option<usize>, pub tailscale_port: Option<usize> }
pub struct LinkRoute { pub user: String, pub host: String, pub port: i64 }
pub struct LinkPair { pub kind: PairKind, pub value: String }
pub struct ConnectInput { pub user: String, pub host: String, pub identity_file: String, pub known_hosts_file: String, pub port: i64, pub batch_mode: bool, pub password_auth: bool }
pub struct KeyEntry { pub id: String, pub name: String, pub key_type: KeyType, pub fingerprint_input: String }
pub struct Removed { pub text: String, pub removed: usize }
pub struct Conn { pub internet: bool, pub category: String }
pub struct Rule { pub on: bool, pub profile: String }
pub struct FwProfile { pub name: String, pub enabled_false: bool }
pub struct FirewallJudgement { pub firewall: Fw, pub blocked: Vec<NetKind> }

// ---------------------------------------------------------------- byte classes
fn is_digit(b: u8) -> bool { b >= 48 && b <= 57 }
fn is_alnum(b: u8) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
// ASCII `\s` / trim set (KD-2: JS adds the Unicode spaces)
fn is_space(b: u8) -> bool { b == 32 || (b >= 9 && b <= 13) }
fn id_byte(b: u8) -> bool { is_alnum(b) || b == 46 || b == 95 || b == 45 }

// ---------------------------------------------------------------- key types (KEY_PREFIX)
pub fn key_type_of(value: &str) -> Option<KeyType> {
    if value == "ssh-ed25519" { return Some(KeyType::Ed25519); }
    if value == "ecdsa-sha2-nistp256" { return Some(KeyType::Ecdsa); }
    if value == "ssh-rsa" { return Some(KeyType::Rsa); }
    None
}

fn has_key_prefix(base64: &str, key_type: KeyType) -> bool {
    match key_type {
        KeyType::Ed25519 => base64.starts_with("AAAAC3NzaC1lZDI1NTE5"),
        KeyType::Ecdsa => base64.starts_with("AAAAE2VjZHNhLXNoYTItbmlzdHAyNTY"),
        KeyType::Rsa => base64.starts_with("AAAAB3NzaC1yc2E"),
    }
}

fn push_key_type(mut s: String, key_type: KeyType) -> String {
    match key_type {
        KeyType::Ed25519 => s.push_str("ssh-ed25519"),
        KeyType::Ecdsa => s.push_str("ecdsa-sha2-nistp256"),
        KeyType::Rsa => s.push_str("ssh-rsa"),
    }
    s
}

// ---------------------------------------------------------------- addresses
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
            v = v * 10 + usize::from(h[i]) - 48;
            i += 1;
        }
        if i == start { return false; }
        if part == 0 { a = v; }
        if part == 1 { b = v; }
        part += 1;
        if part < 4 {
            if i >= n || h[i] != 46 { return false; }
            i += 1;
        }
    }
    if i != n { return false; }
    a == 100 && b >= 64 && b <= 127
}

// split('.') gives 4 parts, each /^\d{1,3}$/ and <= 255
pub fn is_ipv4(value: &str) -> bool {
    let h = value.as_bytes();
    let n = h.len();
    let mut i: usize = 0;
    let mut part: usize = 0;
    if n < 7 || n > 15 { return false; }
    while part < 4 {
        let start = i;
        let mut v: usize = 0;
        while i < n && h[i] != 46 {
            if i - start >= 3 || !is_digit(h[i]) { return false; }
            v = v * 10 + usize::from(h[i]) - 48;
            i += 1;
        }
        if i == start || v > 255 { return false; }
        part += 1;
        if part < 4 {
            if i >= n { return false; }
            i += 1;
        }
    }
    i == n
}

// HOST_LABEL /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$/
fn host_label(label: &str) -> bool {
    let h = label.as_bytes();
    let n = h.len();
    if n < 1 || n > 63 { return false; }
    if !is_alnum(h[0]) || !is_alnum(h[n - 1]) { return false; }
    let mut k: usize = 1;
    while k < n - 1 {
        if !is_alnum(h[k]) && h[k] != 45 { return false; }
        k += 1;
    }
    true
}

pub fn is_valid_ssh_host(value: &str) -> bool {
    let h = value.as_bytes();
    let n = h.len();
    if n == 0 || n > 253 { return false; }
    // /^[\d.]+$/
    let mut k: usize = 0;
    while k < n && (is_digit(h[k]) || h[k] == 46) {
        k += 1;
    }
    if k == n { return is_ipv4(value); }
    // value.split('.').every(label => HOST_LABEL.test(label))
    let mut lo: usize = 0;
    let mut i: usize = 0;
    while i < n {
        if h[i] == 46 {
            if !host_label(&value[lo..i]) { return false; }
            lo = i + 1;
        }
        i += 1;
    }
    host_label(&value[lo..n])
}

pub fn is_valid_ssh_port(value: i64) -> bool { value >= 1 && value <= 65535 }

// ---------------------------------------------------------------- parseSshPublicKey
// BASE64 /^[A-Za-z0-9+/]+={0,2}$/
fn base64_ok(text: &str) -> bool {
    let t = text.as_bytes();
    let n = t.len();
    let mut i: usize = 0;
    while i < n && (is_alnum(t[i]) || t[i] == 43 || t[i] == 47) {
        i += 1;
    }
    if i == 0 { return false; }
    let body = i;
    while i < n && i - body < 2 && t[i] == 61 {
        i += 1;
    }
    i == n
}

// JS `.length` of valid UTF-8: one unit per lead byte, two for a 4-byte sequence.
fn utf16_len(text: &str) -> usize {
    let t = text.as_bytes();
    let n = t.len();
    let mut units: usize = 0;
    let mut k: usize = 0;
    while k < n {
        if t[k] < 128 || t[k] >= 192 { units += 1; }
        if t[k] >= 240 { units += 1; }
        k += 1;
    }
    units
}

// { type, base64, line: `${type} ${base64}` }
fn key_record(base64: &str, key_type: KeyType) -> SshPublicKey {
    let mut line = String::with_capacity(base64.len() + 20);
    line = push_key_type(line, key_type);
    line.push_str(" ");
    line.push_str(base64);
    SshPublicKey { key_type, base64: String::from(base64), line }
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
    let trimmed: &str = &text[lo..hi];
    let s = trimmed.as_bytes();
    let n = s.len();
    if n == 0 || utf16_len(trimmed) > 8192 { return None; }
    let mut k: usize = 0;
    while k < n {
        if s[k] == 13 || s[k] == 10 || s[k] == 0 { return None; }
        k += 1;
    }
    // parts[0], parts[1] of trimmed.split(/\s+/)
    let mut e0: usize = 0;
    while e0 < n && !is_space(s[e0]) {
        e0 += 1;
    }
    let mut s1: usize = e0;
    while s1 < n && is_space(s[s1]) {
        s1 += 1;
    }
    let mut e1: usize = s1;
    while e1 < n && !is_space(s[e1]) {
        e1 += 1;
    }
    let name: &str = &trimmed[0..e0];
    let body: &str = &trimmed[s1..e1];
    match key_type_of(name) {
        Some(key_type) => {
            let size = body.len();
            if size == 0 || size > 8000 || !base64_ok(body) || size % 4 != 0 { return None; }
            if !has_key_prefix(body, key_type) { return None; }
            Some(key_record(body, key_type))
        }
        None => None,
    }
}

fn push_text(mut s: String, x: &str) -> String {
    s.push_str(x);
    s
}

// ---------------------------------------------------------------- buildKnownHostsLine
pub fn build_known_hosts_line(host: &str, port: i64, host_key: &str) -> Option<String> {
    match parse_ssh_public_key(host_key) {
        Some(key) => {
            if !is_valid_ssh_host(host) || !is_valid_ssh_port(port) { return None; }
            let mut s = String::with_capacity(host.len() + 9);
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

// externalPort === SSH_FORBIDDEN_REMOTE_PORT || (tailscalePort !== null && externalPort === tailscalePort)
pub fn forbidden_remote_port(port: i64, tailscale_port: Option<i64>) -> bool {
    if port == SSH_FORBIDDEN_REMOTE_PORT { return true; }
    match tailscale_port {
        Some(tailscale) => port == tailscale,
        None => false,
    }
}

// ---------------------------------------------------------------- value checks
pub fn is_valid_ssh_user(text: &str) -> bool {
    let t = text.as_bytes();
    let n = t.len();
    if n == 0 || n > 64 || t[0] == 45 { return false; }
    let mut word = false;
    for i in 0..n {
        if t[i] == 32 && word { word = false; }
        else if id_byte(t[i]) { word = true; }
        else { return false; }
    }
    word
}

pub fn is_valid_device_id(text: &str) -> bool {
    let t = text.as_bytes();
    let n = t.len();
    if n == 0 || n > 128 { return false; }
    for i in 0..n {
        if !id_byte(t[i]) { return false; }
    }
    true
}

pub fn parse_port(text: &str) -> Option<usize> {
    let t = text.as_bytes();
    let n = t.len();
    if n == 0 || n > 5 { return None; }
    let mut value: usize = 0;
    for i in 0..n {
        let b = t[i];
        if !is_digit(b) { return None; }
        value = value * 10 + usize::from(b) - 48;
    }
    if value < 1 || value > 65535 { return None; }
    Some(value)
}

// ---------------------------------------------------------------- routes
fn valid_route(user: &str, host: &str, port: i64) -> bool {
    is_valid_ssh_user(user) && is_valid_ssh_host(host) && is_valid_ssh_port(port)
}

fn destination(user: &str, host: &str) -> String {
    let mut out = String::with_capacity(user.len() + host.len() + 1);
    out.push_str(user);
    out.push_str("@");
    out.push_str(host);
    out
}

pub fn format_ssh_route(user: &str, host: &str, port: i64) -> Option<String> {
    if !valid_route(user, host, port) { return None; }
    let mut out = destination(user, host);
    if port != 22 {
        out.push_str(":");
        write!(out, "{}", port).unwrap();
    }
    Some(out)
}

pub fn parse_ssh_route(text: &str) -> Option<SshRoute> {
    let t = text.as_bytes();
    let n = t.len();
    let mut at: usize = 0;
    while at < n && t[at] != 64 {
        at += 1;
    }
    if at == 0 || at == n { return None; }
    let mut end: usize = n;
    for i in at + 1..n {
        if t[i] == 58 { end = i; }
    }
    let mut port: usize = 22;
    if end < n {
        match parse_port(&text[end + 1..n]) {
            Some(p) => { port = p; }
            None => { return None; }
        }
    }
    let user: &str = &text[0..at];
    let host: &str = &text[at + 1..end];
    if !is_valid_ssh_user(user) || !is_valid_ssh_host(host) { return None; }
    Some(SshRoute { user: String::from(user), host: String::from(host), port })
}

// ---------------------------------------------------------------- link fields
fn link_host_key(host_key: &Option<String>) -> Option<SshPublicKey> {
    match host_key {
        Some(text) => parse_ssh_public_key(text),
        None => None,
    }
}

fn link_port(value: &Option<String>) -> Option<usize> {
    match value {
        Some(text) => parse_port(text),
        None => None,
    }
}

pub fn parse_ssh_link(routes: &[String], host_key: &Option<String>, external_port: &Option<String>, tailscale_port: &Option<String>) -> SshLink {
    let mut out: Vec<SshRoute> = Vec::new();
    for i in 0..routes.len() {
        if out.len() as i64 >= MAX_ROUTES { break; }
        match parse_ssh_route(&routes[i]) {
            Some(route) => {
                let mut duplicate = false;
                for j in 0..out.len() {
                    if out[j].port == route.port && out[j].user == route.user && out[j].host == route.host {
                        duplicate = true;
                        break;
                    }
                }
                if !duplicate { out.push(route); }
            }
            None => {}
        }
    }
    SshLink { routes: out, host_key: link_host_key(host_key), external_port: link_port(external_port), tailscale_port: link_port(tailscale_port) }
}

fn push_port_pair(mut out: Vec<LinkPair>, kind: PairKind, port: Option<i64>) -> Vec<LinkPair> {
    match port {
        Some(value) => {
            if is_valid_ssh_port(value) {
                let mut text = String::new();
                write!(text, "{}", value).unwrap();
                out.push(LinkPair { kind, value: text });
            }
        }
        None => {}
    }
    out
}

pub fn build_ssh_link_pairs(routes: &[LinkRoute], host_key: &Option<String>, external_port: Option<i64>, tailscale_port: Option<i64>) -> Vec<LinkPair> {
    let mut out: Vec<LinkPair> = Vec::new();
    for i in 0..routes.len() {
        if i as i64 >= MAX_ROUTES { break; }
        match format_ssh_route(&routes[i].user, &routes[i].host, routes[i].port) {
            Some(text) => { out.push(LinkPair { kind: PairKind::Route, value: text }); }
            None => {}
        }
    }
    match link_host_key(host_key) {
        Some(key) => { out.push(LinkPair { kind: PairKind::Key, value: key.line }); }
        None => {}
    }
    out = push_port_pair(out, PairKind::External, external_port);
    push_port_pair(out, PairKind::Tailscale, tailscale_port)
}

// ---------------------------------------------------------------- ssh arguments
// 1..1024 UTF-16 units and none of " % NUL CR LF
fn valid_path(path: &str) -> bool {
    let t = path.as_bytes();
    let n = t.len();
    if n == 0 || n > 4096 { return false; }
    if utf16_len(path) > 1024 { return false; }
    for i in 0..n {
        let b = t[i];
        if b == 34 || b == 37 || b == 0 || b == 13 || b == 10 { return false; }
    }
    true
}

pub fn quote_option_path(path: &str) -> Option<String> {
    if !valid_path(path) { return None; }
    let t = path.as_bytes();
    let n = t.len();
    let windows = (n >= 3 && is_alnum(t[0]) && !is_digit(t[0]) && t[1] == 58 && (t[2] == 47 || t[2] == 92))
        || (n >= 2 && t[0] == 92 && t[1] == 92);
    let mut out = String::with_capacity(n + 2);
    out.push_str("\"");
    let mut start: usize = 0;
    if windows {
        for i in 0..n {
            if t[i] == 92 {
                out.push_str(&path[start..i]);
                out.push_str("/");
                start = i + 1;
            }
        }
    }
    out.push_str(&path[start..n]);
    out.push_str("\"");
    Some(out)
}

fn connection_valid(input: &ConnectInput) -> bool {
    valid_route(&input.user, &input.host, input.port) && valid_path(&input.identity_file) && valid_path(&input.known_hosts_file)
}

fn yes_no(mut text: String, enabled: bool) -> String {
    if enabled {
        text.push_str("yes");
    } else {
        text.push_str("no");
    }
    text
}

fn path_option(prefix: &str, path: &str) -> String {
    let out = String::from(prefix);
    match quote_option_path(path) {
        Some(quoted) => push_text(out, &quoted),
        None => out,
    }
}

fn push_option(mut args: Vec<String>, option: String) -> Vec<String> {
    args.push(String::from("-o"));
    args.push(option);
    args
}

fn connect_options(mut args: Vec<String>, input: &ConnectInput) -> Vec<String> {
    args.push(String::from("-F"));
    args.push(String::from("none"));
    args = push_option(args, yes_no(String::from("BatchMode="), input.batch_mode));
    args = push_option(args, String::from("ExitOnForwardFailure=yes"));
    args = push_option(args, String::from("ServerAliveInterval=15"));
    args = push_option(args, String::from("ServerAliveCountMax=3"));
    args = push_option(args, String::from("IdentitiesOnly=yes"));
    args = push_option(args, path_option("IdentityFile=", &input.identity_file));
    args = push_option(args, path_option("UserKnownHostsFile=", &input.known_hosts_file));
    args = push_option(args, String::from("StrictHostKeyChecking=yes"));
    args = push_option(args, yes_no(String::from("PasswordAuthentication="), input.password_auth));
    args = push_option(args, String::from("KbdInteractiveAuthentication=no"));
    args = push_option(args, String::from("NumberOfPasswordPrompts=1"));
    push_option(args, String::from("ConnectTimeout=10"))
}

fn port_text(port: i64) -> String {
    let mut out = String::new();
    write!(out, "{}", port).unwrap();
    out
}

pub fn build_tunnel_args(input: &ConnectInput, local_port: i64, remote_port: i64, tailscale_port: Option<i64>) -> Result<Vec<String>, ArgsError> {
    if !is_valid_ssh_port(local_port) || !is_valid_ssh_port(remote_port) { return Err(ArgsError::InvalidInput); }
    if forbidden_remote_port(remote_port, tailscale_port) { return Err(ArgsError::ForbiddenRemotePort); }
    if !connection_valid(input) { return Err(ArgsError::InvalidInput); }
    let mut args: Vec<String> = Vec::new();
    args.push(String::from("-N"));
    args = connect_options(args, input);
    let mut forward = String::from("127.0.0.1:");
    write!(forward, "{}", local_port).unwrap();
    forward.push_str(":127.0.0.1:");
    write!(forward, "{}", remote_port).unwrap();
    args.push(String::from("-L"));
    args.push(forward);
    args.push(String::from("-p"));
    args.push(port_text(input.port));
    args.push(destination(&input.user, &input.host));
    Ok(args)
}

pub fn build_command_args(input: &ConnectInput, remote_command: &str) -> Result<Vec<String>, ArgsError> {
    if remote_command.len() == 0 || !connection_valid(input) { return Err(ArgsError::InvalidInput); }
    let mut args: Vec<String> = Vec::new();
    args.push(String::from("-T"));
    args = connect_options(args, input);
    args.push(String::from("-p"));
    args.push(port_text(input.port));
    args.push(destination(&input.user, &input.host));
    args.push(String::from(remote_command));
    Ok(args)
}

// ---------------------------------------------------------------- authorized_keys
pub fn exit_command_for(platform: Platform) -> String {
    match platform {
        Platform::Win32 => String::from("cmd /c exit 0"),
        Platform::Posix => String::from("exit 0"),
    }
}

// byte width of the JS white space / line terminator char starting at k, 0 if none
fn space_at(text: &str, k: usize) -> usize {
    let t = text.as_bytes();
    let n = t.len();
    let c = t[k];
    if is_space(c) { return 1; }
    if c == 194 && n - k >= 2 && t[k + 1] == 160 { return 2; }
    if n - k >= 3 {
        let d = t[k + 1];
        let e = t[k + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((e >= 128 && e <= 138) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

// byte width of the JS white space char that ends the text, 0 if none (end > 0)
fn space_before(text: &str, end: usize) -> usize {
    let t = text.as_bytes();
    let c = t[end - 1];
    if is_space(c) { return 1; }
    if end >= 2 && t[end - 2] == 194 && c == 160 { return 2; }
    if end >= 3 {
        let a = t[end - 3];
        let d = t[end - 2];
        if (a == 225 && d == 154 && c == 128)
            || (a == 226 && d == 128 && ((c >= 128 && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        {
            return 3;
        }
    }
    0
}

fn trim_start_at(text: &str) -> usize {
    let n = text.len();
    let mut i: usize = 0;
    while i < n {
        let width = space_at(text, i);
        if width == 0 { break; }
        i += width;
    }
    i
}

fn trim_end_at(text: &str) -> usize {
    let mut i: usize = text.len();
    while i > 0 {
        let width = space_before(text, i);
        if width == 0 || width > i { break; }
        i -= width;
    }
    i
}

pub fn sanitize_device_name(name: &str) -> String {
    let t = name.as_bytes();
    let n = t.len();
    let mut out = String::new();
    let mut count: usize = 0;
    let mut i: usize = 0;
    while i < n && count < 64 {
        let space = space_at(name, i);
        let b = t[i];
        if space > 0 {
            out.push_str("_");
            count += 1;
            i += space;
        } else if b < 32 || b == 127 {
            i += 1;
        } else {
            let mut width: usize = 1;
            if b >= 240 { width = 4; }
            else if b >= 224 { width = 3; }
            else if b >= 192 { width = 2; }
            if width > n - i { break; }
            out.push_str(&name[i..i + width]);
            count += 1;
            i += width;
        }
    }
    if out.len() == 0 { return String::from("device"); }
    out
}

pub fn build_authorized_key_line(public_key: &str, device_id: &str, device_name: &str, permit_port: i64, platform: Platform) -> Option<String> {
    if !is_valid_device_id(device_id) || !is_valid_ssh_port(permit_port) || permit_port == SSH_FORBIDDEN_REMOTE_PORT { return None; }
    match parse_ssh_public_key(public_key) {
        Some(key) => {
            let mut out = String::from("restrict,port-forwarding,permitopen=\"127.0.0.1:");
            write!(out, "{}", permit_port).unwrap();
            out.push_str("\",command=\"");
            let command = exit_command_for(platform);
            out = push_text(out, &command);
            out.push_str("\" ");
            out = push_text(out, &key.line);
            out.push_str(" lair-device:");
            out.push_str(device_id);
            out.push_str(" ");
            let name = sanitize_device_name(device_name);
            out = push_text(out, &name);
            Some(out)
        }
        None => None,
    }
}

pub fn split_outside_quotes(line: &str) -> Vec<String> {
    let t = line.as_bytes();
    let n = t.len();
    let mut tokens: Vec<String> = Vec::new();
    let mut quoted = false;
    let mut start: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let b = t[i];
        if b == 92 && n - i >= 2 && t[i + 1] == 34 {
            i += 2;
            continue;
        }
        if b == 34 { quoted = !quoted; }
        if !quoted && (b == 32 || b == 9) {
            if i > start { tokens.push(String::from(&line[start..i])); }
            start = i + 1;
        }
        i += 1;
    }
    if start < n { tokens.push(String::from(&line[start..n])); }
    tokens
}

fn marker_id(marker: &str) -> Option<String> {
    let n = marker.len();
    if n <= 12 || !marker.starts_with("lair-device:") { return None; }
    let id: &str = &marker[12..n];
    if !is_valid_device_id(id) { return None; }
    Some(String::from(id))
}

fn parse_authorized_line(line: &str) -> Option<KeyEntry> {
    let lo = trim_start_at(line);
    let rest: &str = &line[lo..];
    let hi = trim_end_at(rest);
    let trimmed: &str = &rest[0..hi];
    if hi == 0 || trimmed.as_bytes()[0] == 35 { return None; }
    let tokens = split_outside_quotes(trimmed);
    let count = tokens.len();
    if count < 2 { return None; }
    for i in 0..count - 1 {
        match key_type_of(&tokens[i]) {
            Some(key_type) => {
                if !base64_ok(&tokens[i + 1]) { continue; }
                if count - i < 3 { return None; }
                match marker_id(&tokens[i + 2]) {
                    Some(id) => {
                        let mut name = String::new();
                        for j in i + 3..count {
                            if j > i + 3 { name.push_str(" "); }
                            name.push_str(&tokens[j]);
                        }
                        let fingerprint: &str = &tokens[i + 1];
                        return Some(KeyEntry { id, name, key_type, fingerprint_input: String::from(fingerprint) });
                    }
                    None => { return None; }
                }
            }
            None => {}
        }
    }
    None
}

pub fn parse_authorized_key_lines(text: &str) -> Vec<KeyEntry> {
    let t = text.as_bytes();
    let n = t.len();
    let mut out: Vec<KeyEntry> = Vec::new();
    let mut start: usize = 0;
    for i in 0..n + 1 {
        if i == n || t[i] == 10 {
            if start < i {
                match parse_authorized_line(&text[start..i]) {
                    Some(entry) => { out.push(entry); }
                    None => {}
                }
            }
            start = i + 1;
        }
    }
    out
}

fn is_device_line(line: &str, device_id: &str) -> bool {
    match parse_authorized_line(line) {
        Some(entry) => entry.id == device_id,
        None => false,
    }
}

pub fn remove_authorized_key_lines(text: &str, device_id: &str) -> Removed {
    if !is_valid_device_id(device_id) { return Removed { text: String::from(text), removed: 0 }; }
    let t = text.as_bytes();
    let n = t.len();
    let mut out = String::new();
    let mut removed: usize = 0;
    let mut start: usize = 0;
    let mut first = true;
    for i in 0..n + 1 {
        if i == n || t[i] == 10 {
            let line: &str = &text[start..i];
            if is_device_line(line, device_id) {
                removed += 1;
            } else {
                if !first { out.push_str("\n"); }
                out.push_str(line);
                first = false;
            }
            start = i + 1;
        }
    }
    Removed { text: out, removed }
}

// ---------------------------------------------------------------- OS state
pub fn parse_systemctl_is_active(output: &str) -> OsState {
    let t = output.as_bytes();
    let n = t.len();
    let mut off = false;
    let mut start: usize = 0;
    for i in 0..n + 1 {
        if i == n || t[i] == 10 {
            let line: &str = &output[start..i];
            let rest: &str = &line[trim_start_at(line)..];
            let word: &str = &rest[0..trim_end_at(rest)];
            if word == "active" { return OsState::On; }
            if word == "inactive" || word == "failed" || word == "activating" || word == "deactivating" { off = true; }
            start = i + 1;
        }
    }
    if off { return OsState::Off; }
    OsState::Unknown
}

fn first_word_end(text: &str) -> usize {
    let n = text.len();
    for i in 0..n {
        if space_at(text, i) > 0 { return i; }
    }
    n
}

pub fn parse_systemd_units(output: &str) -> Vec<SshUnit> {
    let t = output.as_bytes();
    let n = t.len();
    let mut socket = false;
    let mut service = false;
    let mut sshd = false;
    let mut start: usize = 0;
    for i in 0..n + 1 {
        if i == n || t[i] == 10 {
            let line: &str = &output[start..i];
            let rest: &str = &line[trim_start_at(line)..];
            let word: &str = &rest[0..first_word_end(rest)];
            if word == "ssh.socket" { socket = true; }
            if word == "ssh.service" { service = true; }
            if word == "sshd.service" { sshd = true; }
            start = i + 1;
        }
    }
    let mut units: Vec<SshUnit> = Vec::new();
    if socket { units.push(SshUnit::Socket); }
    if service { units.push(SshUnit::Service); }
    if sshd { units.push(SshUnit::Sshd); }
    units
}

pub fn parse_launchctl(exit_code: Option<i64>) -> OsState {
    match exit_code {
        Some(value) => {
            if value == 0 { return OsState::On; }
            if value == 113 { return OsState::Off; }
        }
        None => {}
    }
    OsState::Unknown
}

// ---------------------------------------------------------------- failure text
fn fold(b: u8) -> u8 {
    if b >= 65 && b <= 90 { return b + 32; }
    b
}

fn contains_ci(text: &str, needle: &str) -> bool {
    let t = text.as_bytes();
    let w = needle.as_bytes();
    let n = t.len();
    let m = w.len();
    if m > n { return false; }
    for i in 0..n - m + 1 {
        let mut j: usize = 0;
        while j < m && fold(t[i + j]) == fold(w[j]) {
            j += 1;
        }
        if j == m { return true; }
    }
    false
}

pub fn classify_ssh_failure(stderr: &str) -> Failure {
    if contains_ci(stderr, "Host key verification failed") || contains_ci(stderr, "REMOTE HOST IDENTIFICATION HAS CHANGED") { return Failure::HostKey; }
    if contains_ci(stderr, "forwarding failed") || contains_ci(stderr, "Address already in use") ||
        contains_ci(stderr, "open failed") || contains_ci(stderr, "cannot listen to port") ||
        contains_ci(stderr, "Could not request local forwarding") { return Failure::Forward; }
    if contains_ci(stderr, "Permission denied") || contains_ci(stderr, "Too many authentication failures") { return Failure::Auth; }
    if contains_ci(stderr, "Connection refused") { return Failure::Refused; }
    if contains_ci(stderr, "Unable to negotiate") || contains_ci(stderr, "no matching key exchange") ||
        contains_ci(stderr, "no matching host key type") || contains_ci(stderr, "no matching cipher") ||
        contains_ci(stderr, "no matching MAC") || contains_ci(stderr, "kex_exchange_identification") ||
        contains_ci(stderr, "Connection closed by") || contains_ci(stderr, "Connection reset by") { return Failure::Negotiate; }
    if contains_ci(stderr, "timed out") || contains_ci(stderr, "timeout") { return Failure::Timeout; }
    Failure::Other
}

// ---------------------------------------------------------------- judgeWindowsSshFirewall
fn equals_ci(text: &str, word: &str) -> bool {
    let t = text.as_bytes();
    let w = word.as_bytes();
    let n = t.len();
    if n != w.len() { return false; }
    for j in 0..n {
        if fold(t[j]) != fold(w[j]) { return false; }
    }
    true
}

fn kind_of_category(category: &str) -> Option<NetKind> {
    if equals_ci(category, "public") { return Some(NetKind::Public); }
    if equals_ci(category, "private") { return Some(NetKind::Private); }
    if equals_ci(category, "domainauthenticated") { return Some(NetKind::Domain); }
    None
}

fn is_kind_name(text: &str, kind: NetKind) -> bool {
    match kind {
        NetKind::Public => equals_ci(text, "public"),
        NetKind::Private => equals_ci(text, "private"),
        NetKind::Domain => equals_ci(text, "domain"),
    }
}

fn has_kind(kinds: &[NetKind], kind: NetKind) -> bool {
    for i in 0..kinds.len() {
        if kinds[i] == kind { return true; }
    }
    false
}

fn network_kinds(conns: &[Conn]) -> Vec<NetKind> {
    let mut internet = false;
    for i in 0..conns.len() {
        if conns[i].internet {
            internet = true;
            break;
        }
    }
    let mut kinds: Vec<NetKind> = Vec::new();
    for j in 0..conns.len() {
        if !internet || conns[j].internet {
            match kind_of_category(&conns[j].category) {
                Some(kind) => {
                    if !has_kind(&kinds, kind) { kinds.push(kind); }
                }
                None => {}
            }
        }
    }
    kinds
}

// the rule's Profile text split on /[\s,]+/ names `any` or the kind
fn rule_names(profile: &str, kind: NetKind) -> bool {
    let t = profile.as_bytes();
    let n = t.len();
    let mut lo: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let mut width: usize = 1;
        if t[i] != 44 { width = space_at(profile, i); }
        if width > 0 {
            let name: &str = &profile[lo..i];
            if equals_ci(name, "any") || is_kind_name(name, kind) { return true; }
            i += width;
            lo = i;
        } else {
            i += 1;
        }
    }
    let last: &str = &profile[lo..n];
    equals_ci(last, "any") || is_kind_name(last, kind)
}

// the first firewall profile named like the kind is switched off
fn profile_off(profiles: &[FwProfile], kind: NetKind) -> bool {
    for i in 0..profiles.len() {
        if is_kind_name(&profiles[i].name, kind) { return profiles[i].enabled_false; }
    }
    false
}

fn rule_allows(rule: &Option<Rule>, kind: NetKind) -> bool {
    match rule {
        Some(r) => r.on && rule_names(&r.profile, kind),
        None => false,
    }
}

pub fn judge_firewall(conns: &[Conn], rule: &Option<Rule>, profiles: &Option<Vec<FwProfile>>, rule_error: bool) -> FirewallJudgement {
    let kinds = network_kinds(conns);
    if kinds.len() == 0 { return FirewallJudgement { firewall: Fw::Unknown, blocked: Vec::new() }; }
    let mut blocked: Vec<NetKind> = Vec::new();
    let mut unread = false;
    for i in 0..kinds.len() {
        let kind = kinds[i];
        let mut off = false;
        match profiles {
            Some(list) => { off = profile_off(list, kind); }
            None => { unread = true; }
        }
        if !off && !rule_allows(rule, kind) { blocked.push(kind); }
    }
    if blocked.len() == 0 { return FirewallJudgement { firewall: Fw::Good, blocked }; }
    if rule_error || unread { return FirewallJudgement { firewall: Fw::Unknown, blocked: Vec::new() }; }
    FirewallJudgement { firewall: Fw::Blocked, blocked }
}
