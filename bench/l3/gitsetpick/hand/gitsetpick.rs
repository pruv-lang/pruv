// LMAP-UG hand Rust: git settings decisions of Lair src/backend/git-settings.ts @18e452470.
// Every regex is a byte matcher (no regex crate); bytes are walked as u8 / usize (LMAPHE-S1). Same entries, order and
// helpers as root.pruv. The host runs git / gh / ssh-add / file reads and passes their outputs.
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Helper { Osxkeychain, Manager, Libsecret, Store, Cache, Wincred, Other }
#[derive(Clone, Debug)]
pub struct HttpsOut { pub helper: Option<Helper>, pub plaintext: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Agent { Unknown, Keys, Empty, NoAgent }
#[derive(Clone, Debug)]
pub struct SshOut { pub agent: Agent, pub keys: usize }
#[derive(Clone, Debug)]
pub struct AuthorLocal { pub local_name: bool, pub local_email: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Service { Github, Gitlab, Bitbucket, Azure, GithubEnterprise, Other }
#[derive(Clone, Debug)]
pub struct HostCount { pub host: String, pub count: usize }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AuthKind { Fine, Missing, Old, Error }
#[derive(Clone, Debug)]
pub struct AccountIn { pub login: String, pub active: bool, pub token_source: String }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source { Env, Gh }
#[derive(Clone, Debug)]
pub struct GhAccount { pub user: String, pub active: bool, pub source: Source, pub plaintext: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GhState { Absent, Error, Login, Fine }
#[derive(Clone, Debug)]
pub struct GhHost { pub state: GhState, pub accounts: Vec<GhAccount> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Transport { Https, Ssh }
#[derive(Clone, Debug)]
pub struct Pick { pub folder_at: usize, pub remote: String, pub url: String }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Check { Fine, Timeout, HostkeyChanged, Hostkey, Auth, Network, Missing, Error }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LinuxCmd { Apt, Dnf, Pacman, Zypper }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Platform { Darwin, Win32, Linux }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool { Git, Gh }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlanKind { Xcode, Terminal, Page }
#[derive(Clone, Debug)]
pub struct InstallPlan { pub kind: PlanKind, pub text: String }

// ---------------------------------------------------------------- constants at the pin
const REMOTE_PROJECTS: usize = 50;
const KEY_FILE_MAX: u64 = 16 * 1024;

// ---------------------------------------------------------------- JS white space (copied from bench/l3/hostcli)
// Byte length of a JS white space / line terminator char starting at k, 0 if none.
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (c >= 9 && c <= 13) { return 1; }
    if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }
    if k + 2 < n {
        let d = t[k + 1];
        let e = t[k + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((e >= 128 && e <= 138) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    0
}

// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (c >= 9 && c <= 13) { return 1; }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 { return 2; }
    if hi - lo >= 3 {
        let a = t[hi - 3];
        let d = t[hi - 2];
        if (a == 225 && d == 154 && c == 128)
            || (a == 226 && d == 128 && ((c >= 128 && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        { return 3; }
    }
    0
}

// JS `trim()` of t[a..b] as a byte range
fn trim_range(t: &[u8], a: usize, b: usize) -> (usize, usize) {
    let mut lo = a;
    while lo < b {
        let w = space_at(&t[..b], lo);
        if w == 0 { break; }
        lo += w;
    }
    let mut hi = b;
    while hi > lo {
        let w = space_before(t, lo, hi);
        if w == 0 { break; }
        hi -= w;
    }
    (lo, hi)
}

// JS `trim()`
fn js_trimmed(text: &str) -> &str {
    let (lo, hi) = trim_range(text.as_bytes(), 0, text.len());
    &text[lo..hi]
}

// Byte length of a char `.` does not match (\n \r U+2028 U+2029) at k, 0 if none.
fn line_end_at(t: &[u8], k: usize) -> usize {
    let c = t[k];
    if c == 10 || c == 13 { return 1; }
    if c == 226 && k + 2 < t.len() && t[k + 1] == 128 && (t[k + 2] == 168 || t[k + 2] == 169) { return 3; }
    0
}

fn lower(b: u8) -> u8 { if b >= 65 && b <= 90 { b + 32 } else { b } }

// t[i..] starts with lit, ASCII case-insensitive (lit is lower-case ASCII)
fn eq_ci(t: &[u8], i: usize, lit: &str) -> bool {
    let l = lit.as_bytes();
    if i + l.len() > t.len() { return false; }
    let mut k = 0;
    while k < l.len() {
        if lower(t[i + k]) != l[k] { return false; }
        k += 1;
    }
    true
}

// lit occurs in t, ASCII case-insensitive
fn has_ci(t: &[u8], lit: &str) -> bool {
    let mut i = 0;
    while i + lit.len() <= t.len() {
        if eq_ci(t, i, lit) { return true; }
        i += 1;
    }
    false
}

// t == lit, ASCII case-insensitive
fn same_ci(t: &str, lit: &str) -> bool { t.len() == lit.len() && eq_ci(t.as_bytes(), 0, lit) }

fn ends_ci(t: &str, lit: &str) -> bool { t.len() >= lit.len() && eq_ci(t.as_bytes(), t.len() - lit.len(), lit) }

fn is_word(b: u8) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 95 }

fn push_lower(mut s: String, t: &str) -> String {
    let b = t.as_bytes();
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c >= 65 && c <= 90 {
            s.push((c + 32) as char);
            k += 1;
        } else {
            let mut e = k + 1;
            while e < b.len() && (b[e] & 192) == 128 { e += 1; }
            s.push_str(&t[k..e]);
            k = e;
        }
    }
    s
}

// ---------------------------------------------------------------- configValue (39-42)
pub fn config_value(code: i64, out: &str) -> Option<String> {
    let t = js_trimmed(out);
    if code == 0 && t.len() > 0 { Some(t.to_string()) } else { None }
}

// ---------------------------------------------------------------- helperKind (45-59)
// [a-z0-9-] with /i
fn name_char(b: u8) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 45 }

// (?=["'\s]|$) at k
fn name_end_ok(t: &[u8], k: usize) -> bool { k == t.len() || t[k] == 34 || t[k] == 39 || space_at(t, k) > 0 }

// /(?:^|[\\/])git-credential-([a-z0-9-]+?)(?:\.exe)?(?=["'\s]|$)/i: the name's byte range of the first match
fn credential_name(t: &[u8]) -> Option<(usize, usize)> {
    let mut p = 0;
    while p < t.len() {
        let at = if p == 0 { Some(0) } else if t[p - 1] == 92 || t[p - 1] == 47 { Some(p) } else { None };
        if let Some(s) = at {
            if eq_ci(t, s, "git-credential-") {
                let a = s + 15;
                let mut e = a;
                while e < t.len() && name_char(t[e]) {
                    e += 1;
                    if eq_ci(t, e, ".exe") && name_end_ok(t, e + 4) { return Some((a, e)); }
                    if name_end_ok(t, e) { return Some((a, e)); }
                }
            }
        }
        p += 1;
    }
    None
}

fn helper_of(named: &str) -> Helper {
    if same_ci(named, "osxkeychain") { return Helper::Osxkeychain; }
    if same_ci(named, "manager") || same_ci(named, "manager-core") || same_ci(named, "manager-ui") { return Helper::Manager; }
    if same_ci(named, "libsecret") { return Helper::Libsecret; }
    if same_ci(named, "store") { return Helper::Store; }
    if same_ci(named, "cache") { return Helper::Cache; }
    if same_ci(named, "wincred") { return Helper::Wincred; }
    Helper::Other
}

pub fn helper_kind(value: &str) -> Helper {
    let first = js_trimmed(value);
    let t = first.as_bytes();
    if t.len() > 0 && t[0] == 33 { return Helper::Other; }
    if let Some((a, e)) = credential_name(t) { return helper_of(&first[a..e]); }
    // first.split(/\s+/)[0]
    let mut w = 0;
    while w < t.len() && space_at(t, w) == 0 { w += 1; }
    let mut k = 0;
    while k < w {
        if t[k] == 92 || t[k] == 47 { return helper_of(""); }
        k += 1;
    }
    if w >= 4 && eq_ci(t, w - 4, ".exe") { return helper_of(&first[..w - 4]); }
    helper_of(&first[..w])
}

// ---------------------------------------------------------------- readHttps tail (61-73)
pub fn https_helpers(code: i64, out: &str) -> HttpsOut {
    let mut helper: Option<Helper> = None;
    let mut plaintext = false;
    if code == 0 {
        let t = out.as_bytes();
        // out.replace(/\r?\n$/, '')
        let mut end = t.len();
        if end > 0 && t[end - 1] == 10 {
            end -= 1;
            if end > 0 && t[end - 1] == 13 { end -= 1; }
        }
        let mut lo = 0;
        loop {
            let mut hi = lo;
            while hi < end && t[hi] != 10 { hi += 1; }
            let line = &out[lo..hi];
            if js_trimmed(line).len() == 0 {
                helper = None;
                plaintext = false;
            } else {
                let h = helper_kind(line);
                if let Helper::Store = h { plaintext = true; }
                if helper.is_none() { helper = Some(h); }
            }
            if hi >= end { break; }
            lo = hi + 1;
        }
    }
    HttpsOut { helper, plaintext }
}

// ---------------------------------------------------------------- readSsh tail (94-108)
pub fn ssh_state(found: bool, ok: bool, code: i64, stdout: &str) -> SshOut {
    if !found { return SshOut { agent: Agent::Unknown, keys: 0 }; }
    if ok {
        let t = stdout.as_bytes();
        let mut keys = 0;
        let mut lo = 0;
        loop {
            let mut hi = lo;
            while hi < t.len() && t[hi] != 10 { hi += 1; }
            if js_trimmed(&stdout[lo..hi]).len() > 0 { keys += 1; }
            if hi >= t.len() { break; }
            lo = hi + 1;
        }
        if keys > 0 { return SshOut { agent: Agent::Keys, keys }; }
        return SshOut { agent: Agent::Empty, keys: 0 };
    }
    if code == 1 { return SshOut { agent: Agent::Empty, keys: 0 }; }
    if code == 2 { return SshOut { agent: Agent::NoAgent, keys: 0 }; }
    SshOut { agent: Agent::Unknown, keys: 0 }
}

// ---------------------------------------------------------------- readGit tail (111-120)
pub fn git_version(code: i64, out: &str) -> Option<String> {
    if code != 0 { return None; }
    let v = js_trimmed(out);
    let t = v.as_bytes();
    let mut from = 0;
    // .replace(/^git version\s+/i, '')
    if eq_ci(t, 0, "git version") {
        let mut k = 11;
        while k < t.len() {
            let w = space_at(t, k);
            if w == 0 { break; }
            k += w;
        }
        if k > 11 { from = k; }
    }
    if from < t.len() { Some(v[from..].to_string()) } else { None }
}

// ---------------------------------------------------------------- readAuthor tail (122-138)
pub fn author_local(name_code: i64, name_out: &str, email_code: i64, email_out: &str) -> Option<AuthorLocal> {
    if name_code == 128 || email_code == 128 || (name_code == -1 && email_code == -1) { return None; }
    Some(AuthorLocal {
        local_name: name_code == 0 && js_trimmed(name_out).len() > 0,
        local_email: email_code == 0 && js_trimmed(email_out).len() > 0,
    })
}

// ---------------------------------------------------------------- remoteHost (140-151)
fn alpha(b: u8) -> bool { (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }

// (\[[^\]]+\]|[^/:?#\s]+) at p
fn url_host_at(u: &[u8], p: usize) -> Option<(usize, usize)> {
    if p < u.len() && u[p] == 91 {
        let mut k = p + 1;
        while k < u.len() && u[k] != 93 { k += 1; }
        if k < u.len() && k > p + 1 { return Some((p, k + 1)); }
    }
    let mut k = p;
    while k < u.len() && u[k] != 47 && u[k] != 58 && u[k] != 63 && u[k] != 35 && space_at(u, k) == 0 { k += 1; }
    if k > p { Some((p, k)) } else { None }
}

// /^[a-z][a-z0-9+.-]*:\/\/(?:[^@/\s]*@)?(\[[^\]]+\]|[^/:?#\s]+)/i
fn url_host(u: &[u8]) -> Option<(usize, usize)> {
    if u.len() == 0 || !alpha(u[0]) { return None; }
    let mut i = 1;
    while i < u.len() && (alpha(u[i]) || (u[i] >= 48 && u[i] <= 57) || u[i] == 43 || u[i] == 46 || u[i] == 45) { i += 1; }
    if !(i + 3 <= u.len() && u[i] == 58 && u[i + 1] == 47 && u[i + 2] == 47) { return None; }
    let p = i + 3;
    let mut j = p;
    while j < u.len() && u[j] != 64 && u[j] != 47 && space_at(u, j) == 0 { j += 1; }
    if j < u.len() && u[j] == 64 {
        if let Some(h) = url_host_at(u, j + 1) { return Some(h); }
    }
    url_host_at(u, p)
}

// ([^/:\s]+):(?!\/\/) at p
fn scp_host_at(u: &[u8], p: usize) -> Option<(usize, usize)> {
    let mut k = p;
    while k < u.len() && u[k] != 47 && u[k] != 58 && space_at(u, k) == 0 { k += 1; }
    if k > p && k < u.len() && u[k] == 58 && !(k + 2 < u.len() && u[k + 1] == 47 && u[k + 2] == 47) { return Some((p, k)); }
    None
}

// /^(?:[^@/\s]+@)?([^/:\s]+):(?!\/\/)/
fn scp_host(u: &[u8]) -> Option<(usize, usize)> {
    let mut j = 0;
    while j < u.len() && u[j] != 64 && u[j] != 47 && space_at(u, j) == 0 { j += 1; }
    if j > 0 && j < u.len() && u[j] == 64 {
        if let Some(h) = scp_host_at(u, j + 1) { return Some(h); }
    }
    scp_host_at(u, 0)
}

// UTF-16 length > 1 of a non-empty UTF-8 range
fn units_over_one(u: &[u8], a: usize, b: usize) -> bool {
    let c = u[a];
    let w = if c < 128 { 1 } else if c < 224 { 2 } else if c < 240 { 3 } else { 4 };
    b - a > w || w == 4
}

pub fn remote_host(raw: &str) -> Option<String> {
    let url = js_trimmed(raw);
    let u = url.as_bytes();
    let (mut a, mut b) = match url_host(u) {
        Some(h) => h,
        None => match scp_host(u) {
            Some((a, b)) => {
                if !units_over_one(u, a, b) { return None; }
                (a, b)
            }
            None => return None,
        },
    };
    // .replace(/^\[|\]$/g, '')
    if u[a] == 91 { a += 1; }
    if b > a && u[b - 1] == 93 { b -= 1; }
    let host = push_lower(String::with_capacity(b - a), &url[a..b]);
    if host == "ssh.github.com" { return Some("github.com".to_string()); }
    Some(host)
}

// ---------------------------------------------------------------- serviceOf (153-160)
pub fn service_of(host: &str, gh_hosts: &[String]) -> Service {
    if host == "github.com" { return Service::Github; }
    if host == "gitlab.com" { return Service::Gitlab; }
    if host == "bitbucket.org" { return Service::Bitbucket; }
    if host == "dev.azure.com" || host == "ssh.dev.azure.com" || host.ends_with(".visualstudio.com") { return Service::Azure; }
    let mut i = 0;
    while i < gh_hosts.len() {
        if gh_hosts[i] == host { return Service::GithubEnterprise; }
        i += 1;
    }
    if host.ends_with(".ghe.com") { return Service::GithubEnterprise; }
    Service::Other
}

// ---------------------------------------------------------------- readRemoteHosts (163-187)
// outs / ok: the `git config --get-regexp` output and code === 0 per project folder, in folder order
pub fn remote_counts(outs: &[String], ok: &[bool]) -> Vec<HostCount> {
    let mut n = outs.len();
    if ok.len() < n { n = ok.len(); }
    if n > REMOTE_PROJECTS { n = REMOTE_PROJECTS; }
    let mut hosts: Vec<String> = Vec::new();
    let mut folder_of: Vec<usize> = Vec::new();
    let mut f = 0;
    while f < n {
        if ok[f] {
            let out = &outs[f];
            let t = out.as_bytes();
            let mut lo = 0;
            loop {
                let mut hi = lo;
                while hi < t.len() && t[hi] != 10 { hi += 1; }
                let mut s = lo;
                while s < hi && t[s] != 32 { s += 1; }
                if s < hi && s > lo {
                    if let Some(h) = remote_host(&out[s + 1..hi]).filter(|h| !h.is_empty()) {
                        hosts.push(h);
                        folder_of.push(f);
                    }
                }
                if hi >= t.len() { break; }
                lo = hi + 1;
            }
        }
        f += 1;
    }
    // a host counts once per folder: `last` holds the folder it was last counted in
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut last: HashMap<&str, usize> = HashMap::new();
    let mut order: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < hosts.len() {
        let fo = folder_of[i];
        let h = hosts[i].as_str();
        let fresh = match last.get(h) { Some(lf) => *lf != fo, None => true };
        if fresh {
            last.insert(h, fo);
            match counts.get(h) {
                Some(c) => { let c = *c; counts.insert(h, c + 1); }
                None => { counts.insert(h, 1); order.push(i); }
            }
        }
        i += 1;
    }
    let mut out: Vec<HostCount> = Vec::with_capacity(order.len());
    let mut k = 0;
    while k < order.len() {
        let h = &hosts[order[k]];
        let c = match counts.get(h.as_str()) { Some(c) => *c, None => 0 };
        out.push(HostCount { host: h.clone(), count: c });
        k += 1;
    }
    out
}

// ---------------------------------------------------------------- ghHostState (189-205)
// ENV_TOKEN (github.ts:252)
fn env_token(s: &str) -> bool { s == "GH_TOKEN" || s == "GITHUB_TOKEN" || s == "GH_ENTERPRISE_TOKEN" || s == "GITHUB_ENTERPRISE_TOKEN" }

pub fn gh_host_state(kind: AuthKind, has_entry: bool, entry_ok: bool, accounts: &[AccountIn]) -> GhHost {
    match kind {
        AuthKind::Missing | AuthKind::Old => return GhHost { state: GhState::Absent, accounts: Vec::new() },
        AuthKind::Error => return GhHost { state: GhState::Error, accounts: Vec::new() },
        AuthKind::Fine => {}
    }
    if !has_entry { return GhHost { state: GhState::Login, accounts: Vec::new() }; }
    let mut out: Vec<GhAccount> = Vec::with_capacity(accounts.len());
    let mut i = 0;
    while i < accounts.len() {
        let a = &accounts[i];
        let env = env_token(&a.token_source);
        let src = js_trimmed(&a.token_source);
        let plaintext = !env && src.len() > 0 && !same_ci(src, "keyring");
        out.push(GhAccount { user: a.login.clone(), active: a.active, source: if env { Source::Env } else { Source::Gh }, plaintext });
        i += 1;
    }
    GhHost { state: if entry_ok { GhState::Fine } else { GhState::Error }, accounts: out }
}

// ---------------------------------------------------------------- isGhHelper (330), transportOf (360)
fn has_text(t: &[u8], needle: &[u8]) -> bool {
    let mut i = 0;
    while i + needle.len() <= t.len() {
        let mut k = 0;
        while k < needle.len() && t[i + k] == needle[k] { k += 1; }
        if k == needle.len() { return true; }
        i += 1;
    }
    false
}

pub fn is_gh_helper(value: &str) -> bool { has_text(value.as_bytes(), b"auth git-credential") }

pub fn transport_of(url: &str) -> Transport {
    let u = url.as_bytes();
    if eq_ci(u, 0, "http://") || eq_ci(u, 0, "https://") { Transport::Https } else { Transport::Ssh }
}

// ---------------------------------------------------------------- pickRemote (363-382)
// /^remote\.(.+)\.url (.+)$/ on one line (one trailing \r already cut): (name start, name end) with the url after it
fn remote_line(t: &[u8]) -> Option<(usize, usize)> {
    if !(t.len() >= 7 && &t[..7] == b"remote.") { return None; }
    let mut k = 0;
    while k < t.len() {
        if line_end_at(t, k) > 0 { return None; }
        k += 1;
    }
    // greedy name: the last ".url " with a name before it and a url after it
    if t.len() < 14 { return None; }
    let mut e = t.len() - 6;
    while e >= 8 {
        if &t[e..e + 5] == b".url " { return Some((7, e)); }
        e -= 1;
    }
    None
}

pub fn pick_remote(outs: &[String], ok: &[bool], host: &str) -> Option<Pick> {
    let mut n = outs.len();
    if ok.len() < n { n = ok.len(); }
    if n > REMOTE_PROJECTS { n = REMOTE_PROJECTS; }
    let mut f = 0;
    while f < n {
        if ok[f] {
            let out = &outs[f];
            let t = out.as_bytes();
            let mut first: Option<(usize, usize, usize)> = None;
            let mut lo = 0;
            loop {
                let mut hi = lo;
                while hi < t.len() && t[hi] != 10 { hi += 1; }
                let mut end = hi;
                if end > lo && t[end - 1] == 13 { end -= 1; }
                if let Some((a, b)) = remote_line(&t[lo..end]) {
                    let (na, nb, ua) = (lo + a, lo + b, lo + b + 5);
                    if t[na] != 45 {
                        if let Some(h) = remote_host(&out[ua..end]) {
                            if h == host {
                                if &out[na..nb] == "origin" {
                                    return Some(Pick { folder_at: f, remote: out[na..nb].to_string(), url: out[ua..end].to_string() });
                                }
                                if first.is_none() { first = Some((na, nb, end)); }
                            }
                        }
                    }
                }
                if hi >= t.len() { break; }
                lo = hi + 1;
            }
            if let Some((na, nb, end)) = first {
                return Some(Pick { folder_at: f, remote: out[na..nb].to_string(), url: out[nb + 5..end].to_string() });
            }
        }
        f += 1;
    }
    None
}

// ---------------------------------------------------------------- classifyCheck (384-395)
// /No .* host key is known/i: "no " then " host key is known" later on the same line
fn no_host_key(t: &[u8]) -> bool {
    let mut i = 0;
    while i + 3 <= t.len() {
        if eq_ci(t, i, "no ") {
            let mut k = i + 3;
            while k < t.len() {
                if eq_ci(t, k, " host key is known") { return true; }
                if line_end_at(t, k) > 0 { break; }
                k += 1;
            }
        }
        i += 1;
    }
    false
}

// /<head>\s*40[13]\b/i
fn code_40x(t: &[u8], head: &str) -> bool {
    let mut i = 0;
    while i + head.len() <= t.len() {
        if eq_ci(t, i, head) {
            let mut k = i + head.len();
            while k < t.len() {
                let w = space_at(t, k);
                if w == 0 { break; }
                k += w;
            }
            if k + 3 <= t.len() && t[k] == 52 && t[k + 1] == 48 && (t[k + 2] == 49 || t[k + 2] == 51) && (k + 3 == t.len() || !is_word(t[k + 3])) {
                return true;
            }
        }
        i += 1;
    }
    false
}

pub fn classify_check(code: i64, err: &str, timed_out: bool, overflow: bool) -> Check {
    if overflow || (!timed_out && code == 0) { return Check::Fine; }
    if timed_out { return Check::Timeout; }
    let t = err.as_bytes();
    if has_ci(t, "remote host identification has changed") { return Check::HostkeyChanged; }
    if has_ci(t, "host key verification failed") || no_host_key(t) { return Check::Hostkey; }
    if has_ci(t, "authentication failed") || has_ci(t, "could not read username") || has_ci(t, "terminal prompts disabled")
        || has_ci(t, "permission denied (publickey") || code_40x(t, "http") || code_40x(t, "error:")
    { return Check::Auth; }
    if has_ci(t, "could not resolve host") || has_ci(t, "nodename nor servname") || has_ci(t, "connection refused")
        || has_ci(t, "timed out") || has_ci(t, "network is unreachable")
    { return Check::Network; }
    if has_ci(t, "repository not found") || has_ci(t, "not found") || has_ci(t, "does not appear to be a git repository") { return Check::Missing; }
    Check::Error
}

// ---------------------------------------------------------------- linuxGitCommand (465-479)
fn starts(t: &[u8], i: usize, lit: &[u8]) -> bool { i + lit.len() <= t.len() && &t[i..i + lit.len()] == lit }

// the value range of the first `name=` line: trimmed, one quote cut at each end
fn os_value(text: &str, name: &[u8]) -> Option<(usize, usize)> {
    let t = text.as_bytes();
    let mut lo = 0;
    loop {
        let mut hi = lo;
        while hi < t.len() && t[hi] != 10 { hi += 1; }
        if starts(t, lo, name) {
            let (a, hb) = trim_range(t, lo + name.len(), hi);
            let mut b = hb;
            let mut a2 = a;
            if a2 < b && (t[a2] == 34 || t[a2] == 39) { a2 += 1; }
            if b > a2 && (t[b - 1] == 34 || t[b - 1] == 39) { b -= 1; }
            return Some((a2, b));
        }
        if hi >= t.len() { return None; }
        lo = hi + 1;
    }
}

fn command_of(w: &[u8]) -> Option<LinuxCmd> {
    if w == b"debian" || w == b"ubuntu" { return Some(LinuxCmd::Apt); }
    if w == b"fedora" || w == b"rhel" || w == b"centos" { return Some(LinuxCmd::Dnf); }
    if w == b"arch" { return Some(LinuxCmd::Pacman); }
    if w == b"suse" || starts(w, 0, b"opensuse") { return Some(LinuxCmd::Zypper); }
    None
}

// the first known word of text[a..b] (lower-cased, split on JS white space)
fn first_known(t: &[u8], a: usize, b: usize) -> Option<LinuxCmd> {
    let mut k = a;
    while k < b {
        let w = space_at(&t[..b], k);
        if w > 0 { k += w; continue; }
        let s = k;
        while k < b && space_at(&t[..b], k) == 0 { k += 1; }
        let mut word: Vec<u8> = Vec::with_capacity(k - s);
        let mut j = s;
        while j < k { word.push(lower(t[j])); j += 1; }
        if let Some(c) = command_of(&word) { return Some(c); }
    }
    None
}

pub fn linux_git_command(os_release: &str) -> Option<LinuxCmd> {
    let t = os_release.as_bytes();
    if let Some((a, b)) = os_value(os_release, b"ID=") {
        if let Some(c) = first_known(t, a, b) { return Some(c); }
    }
    if let Some((a, b)) = os_value(os_release, b"ID_LIKE=") {
        if let Some(c) = first_known(t, a, b) { return Some(c); }
    }
    None
}

// ---------------------------------------------------------------- installPlan (481-497)
fn linux_text(c: LinuxCmd) -> &'static str {
    match c {
        LinuxCmd::Apt => "sudo apt install git",
        LinuxCmd::Dnf => "sudo dnf install git",
        LinuxCmd::Pacman => "sudo pacman -S git",
        LinuxCmd::Zypper => "sudo zypper install git",
    }
}

pub fn install_plan(platform: Platform, tool: Tool, brew: bool, winget: bool, linux: Option<LinuxCmd>) -> InstallPlan {
    let git = match tool { Tool::Git => true, Tool::Gh => false };
    match platform {
        Platform::Darwin => {
            if git { return InstallPlan { kind: PlanKind::Xcode, text: String::new() }; }
            if brew { return InstallPlan { kind: PlanKind::Terminal, text: "brew install gh".to_string() }; }
            InstallPlan { kind: PlanKind::Page, text: "https://cli.github.com".to_string() }
        }
        Platform::Win32 => {
            if winget {
                let id = if git { "Git.Git" } else { "GitHub.cli" };
                let mut s = String::with_capacity(48);
                s.push_str("winget install --id ");
                s.push_str(id);
                s.push_str(" -e --source winget");
                return InstallPlan { kind: PlanKind::Terminal, text: s };
            }
            InstallPlan { kind: PlanKind::Page, text: (if git { "https://git-scm.com/download/win" } else { "https://cli.github.com" }).to_string() }
        }
        Platform::Linux => {
            if !git { return InstallPlan { kind: PlanKind::Page, text: "https://github.com/cli/cli/blob/trunk/docs/install_linux.md".to_string() }; }
            match linux {
                Some(c) => InstallPlan { kind: PlanKind::Terminal, text: linux_text(c).to_string() },
                None => InstallPlan { kind: PlanKind::Page, text: "https://git-scm.com/download/linux".to_string() },
            }
        }
    }
}

// ---------------------------------------------------------------- sameList (585)
pub fn same_list(a: &[String], b: &[String]) -> bool {
    if a.len() != b.len() { return false; }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] { return false; }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------- agentKeys line parse (645-661)
pub fn agent_keys(stdout: &str) -> Vec<String> {
    let t = stdout.as_bytes();
    let mut all: Vec<String> = Vec::new();
    let mut lo = 0;
    loop {
        let mut hi = lo;
        while hi < t.len() && t[hi] != 10 { hi += 1; }
        let line = js_trimmed(&stdout[lo..hi]);
        let l = line.as_bytes();
        // const [kind, blob] = line.trim().split(/\s+/)
        let mut k = 0;
        while k < l.len() && space_at(l, k) == 0 { k += 1; }
        let ke = k;
        while k < l.len() {
            let w = space_at(l, k);
            if w == 0 { break; }
            k += w;
        }
        let bs = k;
        while k < l.len() && space_at(l, k) == 0 { k += 1; }
        if ke > 0 && k > bs {
            let mut s = String::with_capacity(ke + 1 + k - bs);
            s.push_str(&line[..ke]);
            s.push(' ');
            s.push_str(&line[bs..k]);
            all.push(s);
        }
        if hi >= t.len() { break; }
        lo = hi + 1;
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < all.len() {
        if seen.insert(&all[i]) { out.push(all[i].clone()); }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- readPublicKey (663-680)
pub fn pub_name_ok(name: &str) -> bool {
    let t = name.as_bytes();
    if !ends_ci(name, ".pub") { return false; }
    let mut k = 0;
    while k < t.len() {
        if t[k] == 47 || t[k] == 92 { return false; }
        k += 1;
    }
    true
}

pub fn public_key_line(is_file: bool, size: u64, text: &str) -> Option<String> {
    if !is_file || size > KEY_FILE_MAX { return None; }
    let t = text.as_bytes();
    let mut found: Option<(usize, usize)> = None;
    let mut lo = 0;
    loop {
        let mut hi = lo;
        while hi < t.len() && t[hi] != 10 { hi += 1; }
        let mut end = hi;
        if end > lo && t[end - 1] == 13 { end -= 1; }
        let (a, b) = trim_range(t, lo, end);
        if b > a {
            if found.is_some() { return None; }
            found = Some((a, b));
        }
        if hi >= t.len() { break; }
        lo = hi + 1;
    }
    let (a, b) = found?;
    let l = &t[a..b];
    let p = if starts(l, 0, b"ssh-") { 4 } else if starts(l, 0, b"ecdsa-") { 6 } else if starts(l, 0, b"sk-") { 3 } else { return None };
    let mut k = p;
    while k < l.len() {
        if space_at(l, k) > 0 { return Some(text[a..b].to_string()); }
        k += 1;
    }
    None
}
