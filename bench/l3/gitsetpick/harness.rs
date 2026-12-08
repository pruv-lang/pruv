#![allow(dead_code, unused_imports, unused_macros)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static METER: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

fn measure<T>(n: usize, mut f: impl FnMut() -> T) -> (T, u128, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..n { black_box(f()); }
    let answer = black_box(f());
    (answer, start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline)
}

type Words<'a> = std::str::SplitWhitespace<'a>;
fn word<'a>(p: &mut Words<'a>) -> &'a str { p.next().unwrap() }
fn num(p: &mut Words) -> i64 { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn strs(p: &mut Words) -> Vec<String> { (0..num(p)).map(|_| s(p)).collect() }
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn hexlist(v: &[String]) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|t| hex(t)).collect::<Vec<_>>().join(",") } }
fn opt_hex(o: &Option<String>) -> String { o.as_ref().map_or("-".to_string(), |t| hex(t)) }
// folders: count, then (ok, output) per folder
fn folders(p: &mut Words) -> (Vec<String>, Vec<bool>) {
    let n = num(p);
    let mut outs = Vec::new();
    let mut ok = Vec::new();
    for _ in 0..n { ok.push(flag(p)); outs.push(s(p)); }
    (outs, ok)
}

macro_rules! conv {
    ($x:expr, $fm:ident, $tm:path, $E:ident, $($v:ident),*) => {{ use $tm as to; match $x { $($fm::$E::$v => to::$E::$v),* } }};
}

// One surface over hand Rust and the two Pruv back ends. Inputs are converted to each lane's own types before any timed
// call (`Oks`, `Accts`); outputs come back as hand types for the answer text. `p_*` are the perf forms: the work and a
// checksum, with no conversion.
trait Lane {
    type Oks; type Accts;
    fn oks(v: &[bool]) -> Self::Oks;
    fn accts(a: &[hand::AccountIn]) -> Self::Accts;
    fn config_value(code: i64, out: &str) -> Option<String>;
    fn helper(v: &str) -> hand::Helper;
    fn https(code: i64, out: &str) -> hand::HttpsOut;
    fn ssh(found: bool, ok: bool, code: i64, out: &str) -> hand::SshOut;
    fn git_version(code: i64, out: &str) -> Option<String>;
    fn author(nc: i64, no: &str, ec: i64, eo: &str) -> Option<hand::AuthorLocal>;
    fn host(raw: &str) -> Option<String>;
    fn service(host: &str, gh: &Vec<String>) -> hand::Service;
    fn counts(outs: &Vec<String>, ok: &Self::Oks) -> Vec<hand::HostCount>;
    fn gh(kind: hand::AuthKind, has: bool, ok: bool, a: &Self::Accts) -> hand::GhHost;
    fn is_gh(v: &str) -> bool;
    fn transport(u: &str) -> hand::Transport;
    fn pick(outs: &Vec<String>, ok: &Self::Oks, host: &str) -> Option<hand::Pick>;
    fn classify(code: i64, err: &str, t: bool, o: bool) -> hand::Check;
    fn linux(os: &str) -> Option<hand::LinuxCmd>;
    fn install(p: hand::Platform, t: hand::Tool, brew: bool, winget: bool, linux: Option<hand::LinuxCmd>) -> hand::InstallPlan;
    fn same(a: &Vec<String>, b: &Vec<String>) -> bool;
    fn agent_keys(out: &str) -> Vec<String>;
    fn pub_ok(name: &str) -> bool;
    fn pubkey(is_file: bool, size: u64, text: &str) -> Option<String>;
    fn p_https(out: &str) -> usize;
    fn p_counts(outs: &Vec<String>, ok: &Self::Oks) -> usize;
    fn p_service(host: &str, gh: &Vec<String>) -> usize;
    fn p_pick(outs: &Vec<String>, ok: &Self::Oks, host: &str) -> usize;
    fn p_classify(err: &str) -> usize;
    fn p_agent(out: &str) -> usize;
    fn p_linux(os: &str) -> usize;
    fn p_install(git: bool) -> usize;
    fn p_pubkey(text: &str) -> usize;
    fn p_gh(a: &Self::Accts) -> usize;
}

macro_rules! native_lane {
    ($lane:ident, $m:ident) => {
        struct $lane;
        impl Lane for $lane {
            type Oks = Vec<bool>; type Accts = Vec<$m::AccountIn>;
            fn oks(v: &[bool]) -> Self::Oks { v.to_vec() }
            fn accts(a: &[hand::AccountIn]) -> Self::Accts {
                a.iter().map(|x| $m::AccountIn { login: x.login.clone(), active: x.active, token_source: x.token_source.clone() }).collect()
            }
            fn config_value(code: i64, out: &str) -> Option<String> { $m::config_value(code, out) }
            fn helper(v: &str) -> hand::Helper { conv!($m::helper_kind(v), $m, hand, Helper, Osxkeychain, Manager, Libsecret, Store, Cache, Wincred, Other) }
            fn https(code: i64, out: &str) -> hand::HttpsOut {
                let r = $m::https_helpers(code, out);
                hand::HttpsOut { helper: r.helper.map(|h| conv!(h, $m, hand, Helper, Osxkeychain, Manager, Libsecret, Store, Cache, Wincred, Other)), plaintext: r.plaintext }
            }
            fn ssh(found: bool, ok: bool, code: i64, out: &str) -> hand::SshOut {
                let r = $m::ssh_state(found, ok, code, out);
                hand::SshOut { agent: conv!(r.agent, $m, hand, Agent, Unknown, Keys, Empty, NoAgent), keys: r.keys as usize }
            }
            fn git_version(code: i64, out: &str) -> Option<String> { $m::git_version(code, out) }
            fn author(nc: i64, no: &str, ec: i64, eo: &str) -> Option<hand::AuthorLocal> {
                $m::author_local(nc, no, ec, eo).map(|a| hand::AuthorLocal { local_name: a.local_name, local_email: a.local_email })
            }
            fn host(raw: &str) -> Option<String> { $m::remote_host(raw) }
            fn service(host: &str, gh: &Vec<String>) -> hand::Service { conv!($m::service_of(host, gh), $m, hand, Service, Github, Gitlab, Bitbucket, Azure, GithubEnterprise, Other) }
            fn counts(outs: &Vec<String>, ok: &Self::Oks) -> Vec<hand::HostCount> {
                $m::remote_counts(outs, ok).into_iter().map(|c| hand::HostCount { host: c.host, count: c.count as usize }).collect()
            }
            fn gh(kind: hand::AuthKind, has: bool, ok: bool, a: &Self::Accts) -> hand::GhHost {
                let r = $m::gh_host_state(conv!(kind, hand, $m, AuthKind, Fine, Missing, Old, Error), has, ok, a);
                hand::GhHost {
                    state: conv!(r.state, $m, hand, GhState, Absent, Error, Login, Fine),
                    accounts: r.accounts.into_iter().map(|x| hand::GhAccount { user: x.user, active: x.active, source: conv!(x.source, $m, hand, Source, Env, Gh), plaintext: x.plaintext }).collect(),
                }
            }
            fn is_gh(v: &str) -> bool { $m::is_gh_helper(v) }
            fn transport(u: &str) -> hand::Transport { conv!($m::transport_of(u), $m, hand, Transport, Https, Ssh) }
            fn pick(outs: &Vec<String>, ok: &Self::Oks, host: &str) -> Option<hand::Pick> {
                $m::pick_remote(outs, ok, host).map(|x| hand::Pick { folder_at: x.folder_at as usize, remote: x.remote, url: x.url })
            }
            fn classify(code: i64, err: &str, t: bool, o: bool) -> hand::Check {
                conv!($m::classify_check(code, err, t, o), $m, hand, Check, Fine, Timeout, HostkeyChanged, Hostkey, Auth, Network, Missing, Error)
            }
            fn linux(os: &str) -> Option<hand::LinuxCmd> { $m::linux_git_command(os).map(|c| conv!(c, $m, hand, LinuxCmd, Apt, Dnf, Pacman, Zypper)) }
            fn install(p: hand::Platform, t: hand::Tool, brew: bool, winget: bool, linux: Option<hand::LinuxCmd>) -> hand::InstallPlan {
                let r = $m::install_plan(conv!(p, hand, $m, Platform, Darwin, Win32, Linux), conv!(t, hand, $m, Tool, Git, Gh), brew, winget, linux.map(|c| conv!(c, hand, $m, LinuxCmd, Apt, Dnf, Pacman, Zypper)));
                hand::InstallPlan { kind: conv!(r.kind, $m, hand, PlanKind, Xcode, Terminal, Page), text: r.text }
            }
            fn same(a: &Vec<String>, b: &Vec<String>) -> bool { $m::same_list(a, b) }
            fn agent_keys(out: &str) -> Vec<String> { $m::agent_keys(out) }
            fn pub_ok(name: &str) -> bool { $m::pub_name_ok(name) }
            fn pubkey(is_file: bool, size: u64, text: &str) -> Option<String> { $m::public_key_line(is_file, size, text) }
            fn p_https(out: &str) -> usize { let r = $m::https_helpers(0, out); r.plaintext as usize + r.helper.is_some() as usize * 2 }
            fn p_counts(outs: &Vec<String>, ok: &Self::Oks) -> usize { $m::remote_counts(outs, ok).iter().map(|c| c.host.len() + c.count as usize).sum() }
            fn p_service(host: &str, gh: &Vec<String>) -> usize { $m::service_of(host, gh) as usize }
            fn p_pick(outs: &Vec<String>, ok: &Self::Oks, host: &str) -> usize { $m::pick_remote(outs, ok, host).map_or(0, |x| x.folder_at as usize + x.url.len()) }
            fn p_classify(err: &str) -> usize { $m::classify_check(128, err, false, false) as usize }
            fn p_agent(out: &str) -> usize { $m::agent_keys(out).len() }
            fn p_linux(os: &str) -> usize { $m::linux_git_command(os).map_or(9, |c| c as usize) }
            fn p_install(git: bool) -> usize {
                $m::install_plan($m::Platform::Win32, if git { $m::Tool::Git } else { $m::Tool::Gh }, false, true, None).text.len()
            }
            fn p_pubkey(text: &str) -> usize { $m::public_key_line(true, text.len() as u64, text).map_or(0, |k| k.len()) }
            fn p_gh(a: &Self::Accts) -> usize { $m::gh_host_state($m::AuthKind::Fine, true, true, a).accounts.iter().map(|x| x.plaintext as usize + x.user.len()).sum() }
        }
    };
}
native_lane!(HandLane, hand);
#[cfg(not(llvm))]
native_lane!(SolLane, sol);

#[cfg(llvm)]
struct SolLane;
#[cfg(llvm)]
mod llvm_lane {
    use super::*;
    use crate::sol::{self, pruv_elements as pe, pruv_owned::{PruvOwned, PruvText}};
    fn own(t: &PruvText) -> String { String::from_utf8(t.as_slice().to_vec()).unwrap() }
    fn lx(c: hand::LinuxCmd) -> sol::LinuxCmd { conv!(c, hand, sol, LinuxCmd, Apt, Dnf, Pacman, Zypper) }
    impl Lane for SolLane {
        type Oks = PruvOwned<bool>; type Accts = PruvOwned<pe::AccountIn>;
        fn oks(v: &[bool]) -> Self::Oks { PruvOwned::from_slice(v) }
        fn accts(a: &[hand::AccountIn]) -> Self::Accts {
            let mut o = PruvOwned::with_capacity(a.len());
            for x in a { o.push(pe::AccountIn { login: PruvOwned::from_str(&x.login), active: x.active, token_source: PruvOwned::from_str(&x.token_source) }); }
            o
        }
        fn config_value(code: i64, out: &str) -> Option<String> { sol::config_value(code, out) }
        fn helper(v: &str) -> hand::Helper { conv!(sol::helper_kind(v), sol, hand, Helper, Osxkeychain, Manager, Libsecret, Store, Cache, Wincred, Other) }
        fn https(code: i64, out: &str) -> hand::HttpsOut {
            let r = sol::https_helpers(code, out);
            hand::HttpsOut { helper: r.helper.map(|h| conv!(h, sol, hand, Helper, Osxkeychain, Manager, Libsecret, Store, Cache, Wincred, Other)), plaintext: r.plaintext }
        }
        fn ssh(found: bool, ok: bool, code: i64, out: &str) -> hand::SshOut {
            let r = sol::ssh_state(found, ok, code, out);
            hand::SshOut { agent: conv!(r.agent, pe, hand, Agent, Unknown, Keys, Empty, NoAgent), keys: r.keys as usize }
        }
        fn git_version(code: i64, out: &str) -> Option<String> { sol::git_version(code, out) }
        fn author(nc: i64, no: &str, ec: i64, eo: &str) -> Option<hand::AuthorLocal> {
            sol::author_local(nc, no, ec, eo).map(|a| hand::AuthorLocal { local_name: a.local_name, local_email: a.local_email })
        }
        fn host(raw: &str) -> Option<String> { sol::remote_host(raw) }
        fn service(host: &str, gh: &Vec<String>) -> hand::Service { conv!(sol::service_of(host, gh), sol, hand, Service, Github, Gitlab, Bitbucket, Azure, GithubEnterprise, Other) }
        fn counts(outs: &Vec<String>, ok: &Self::Oks) -> Vec<hand::HostCount> {
            sol::remote_counts(outs, ok).as_slice().iter().map(|c| hand::HostCount { host: own(&c.host), count: c.count as usize }).collect()
        }
        fn gh(kind: hand::AuthKind, has: bool, ok: bool, a: &Self::Accts) -> hand::GhHost {
            let r = sol::gh_host_state(conv!(kind, hand, sol, AuthKind, Fine, Missing, Old, Error), has, ok, a);
            hand::GhHost {
                state: conv!(r.state, pe, hand, GhState, Absent, Error, Login, Fine),
                accounts: r.accounts.as_slice().iter().map(|x| hand::GhAccount { user: own(&x.user), active: x.active, source: conv!(x.source, pe, hand, Source, Env, Gh), plaintext: x.plaintext }).collect(),
            }
        }
        fn is_gh(v: &str) -> bool { sol::is_gh_helper(v) }
        fn transport(u: &str) -> hand::Transport { conv!(sol::transport_of(u), sol, hand, Transport, Https, Ssh) }
        fn pick(outs: &Vec<String>, ok: &Self::Oks, host: &str) -> Option<hand::Pick> {
            sol::pick_remote(outs, ok, host).map(|x| hand::Pick { folder_at: x.folder_at as usize, remote: x.remote, url: x.url })
        }
        fn classify(code: i64, err: &str, t: bool, o: bool) -> hand::Check {
            conv!(sol::classify_check(code, err, t, o), sol, hand, Check, Fine, Timeout, HostkeyChanged, Hostkey, Auth, Network, Missing, Error)
        }
        fn linux(os: &str) -> Option<hand::LinuxCmd> { sol::linux_git_command(os).map(|c| conv!(c, sol, hand, LinuxCmd, Apt, Dnf, Pacman, Zypper)) }
        fn install(p: hand::Platform, t: hand::Tool, brew: bool, winget: bool, linux: Option<hand::LinuxCmd>) -> hand::InstallPlan {
            let r = sol::install_plan(conv!(p, hand, sol, Platform, Darwin, Win32, Linux), conv!(t, hand, sol, Tool, Git, Gh), brew, winget, linux.map(lx));
            hand::InstallPlan { kind: conv!(r.kind, pe, hand, PlanKind, Xcode, Terminal, Page), text: own(&r.text) }
        }
        fn same(a: &Vec<String>, b: &Vec<String>) -> bool { sol::same_list(a, b) }
        fn agent_keys(out: &str) -> Vec<String> { sol::agent_keys(out) }
        fn pub_ok(name: &str) -> bool { sol::pub_name_ok(name) }
        fn pubkey(is_file: bool, size: u64, text: &str) -> Option<String> { sol::public_key_line(is_file, size, text) }
        fn p_https(out: &str) -> usize { let r = sol::https_helpers(0, out); r.plaintext as usize + r.helper.is_some() as usize * 2 }
        fn p_counts(outs: &Vec<String>, ok: &Self::Oks) -> usize { sol::remote_counts(outs, ok).as_slice().iter().map(|c| c.host.len() + c.count as usize).sum() }
        fn p_service(host: &str, gh: &Vec<String>) -> usize { sol::service_of(host, gh) as usize }
        fn p_pick(outs: &Vec<String>, ok: &Self::Oks, host: &str) -> usize { sol::pick_remote(outs, ok, host).map_or(0, |x| x.folder_at as usize + x.url.len()) }
        fn p_classify(err: &str) -> usize { sol::classify_check(128, err, false, false) as usize }
        fn p_agent(out: &str) -> usize { sol::agent_keys(out).len() }
        fn p_linux(os: &str) -> usize { sol::linux_git_command(os).map_or(9, |c| c as usize) }
        fn p_install(git: bool) -> usize {
            sol::install_plan(sol::Platform::Win32, if git { sol::Tool::Git } else { sol::Tool::Gh }, false, true, None).text.len()
        }
        fn p_pubkey(text: &str) -> usize { sol::public_key_line(true, text.len() as u64, text).map_or(0, |k| k.len()) }
        fn p_gh(a: &Self::Accts) -> usize { sol::gh_host_state(sol::AuthKind::Fine, true, true, a).accounts.as_slice().iter().map(|x| x.plaintext as usize + x.user.len()).sum() }
    }
}

macro_rules! run {
    ($n:expr, $body:expr) => {{ let (v, t, a, pk) = measure($n, || $body); (v.to_string(), t, a, pk) }};
}

fn helper_name(h: hand::Helper) -> &'static str {
    match h {
        hand::Helper::Osxkeychain => "osxkeychain", hand::Helper::Manager => "manager", hand::Helper::Libsecret => "libsecret", hand::Helper::Store => "store",
        hand::Helper::Cache => "cache", hand::Helper::Wincred => "wincred", hand::Helper::Other => "other",
    }
}
fn service_name(s: hand::Service) -> &'static str {
    match s {
        hand::Service::Github => "github", hand::Service::Gitlab => "gitlab", hand::Service::Bitbucket => "bitbucket", hand::Service::Azure => "azure",
        hand::Service::GithubEnterprise => "github-enterprise", hand::Service::Other => "other",
    }
}

fn case<L: Lane>(line: &str, n: usize) -> (String, u128, usize, usize) {
    let mut p = line.split_whitespace();
    let p = &mut p;
    match word(p) {
        // configValue: the host's mapped code (timed out / thrown = -1) and output
        "V" => { let code = num(p); (opt_hex(&L::config_value(code, &s(p))), 0, 0, 0) }
        // readHttps tail
        "T" => {
            let code = num(p);
            let r = L::https(code, &s(p));
            (format!("{}/{}", r.helper.map_or("none", helper_name), r.plaintext as u8), 0, 0, 0)
        }
        // helperKind alone
        "W" => (helper_name(L::helper(&s(p))).to_string(), 0, 0, 0),
        // readSsh tail: found, ran without error, error code (-9 = not a number), stdout
        "S" => {
            let (found, ok, code) = (flag(p), flag(p), num(p));
            let r = L::ssh(found, ok, code, &s(p));
            (match r.agent { hand::Agent::Keys => format!("keys/{}", r.keys), hand::Agent::Empty => "empty".into(), hand::Agent::NoAgent => "none".into(), hand::Agent::Unknown => "unknown".into() }, 0, 0, 0)
        }
        "R" => { let code = num(p); (opt_hex(&L::git_version(code, &s(p))), 0, 0, 0) }
        "U" => {
            let (nc, no, ec, eo) = (num(p), s(p), num(p), s(p));
            (match L::author(nc, &no, ec, &eo) { None => "-".into(), Some(a) => format!("{}{}", a.local_name as u8, a.local_email as u8) }, 0, 0, 0)
        }
        // remoteHost, then serviceOf on the host it gives
        "H" => {
            let raw = s(p);
            let gh = strs(p);
            (match L::host(&raw) { None => "-".into(), Some(h) => format!("{}/{}", hex(&h), service_name(L::service(&h, &gh))) }, 0, 0, 0)
        }
        "C" => {
            let (outs, ok) = folders(p);
            let r = L::counts(&outs, &L::oks(&ok));
            (if r.is_empty() { "_".into() } else { r.iter().map(|c| format!("{}={}", hex(&c.host), c.count)).collect::<Vec<_>>().join(",") }, 0, 0, 0)
        }
        // ghHostState: kind f/m/o/e, has entry, entry state success, accounts
        "A" => {
            let kind = match word(p) { "f" => hand::AuthKind::Fine, "m" => hand::AuthKind::Missing, "o" => hand::AuthKind::Old, _ => hand::AuthKind::Error };
            let (has, ok) = (flag(p), flag(p));
            let na = num(p);
            let accts: Vec<hand::AccountIn> = (0..na).map(|_| { let login = s(p); let active = flag(p); hand::AccountIn { login, active, token_source: s(p) } }).collect();
            let r = L::gh(kind, has, ok, &L::accts(&accts));
            let state = match r.state { hand::GhState::Absent => return ("U".into(), 0, 0, 0), hand::GhState::Error => "error", hand::GhState::Login => "login", hand::GhState::Fine => "ok" };
            let acc: Vec<String> = r.accounts.iter().map(|x| format!("{}/{}/{}/{}", hex(&x.user), x.active as u8, match x.source { hand::Source::Env => "env", hand::Source::Gh => "gh" }, x.plaintext as u8)).collect();
            (format!("{state}:{}", acc.join(";")), 0, 0, 0)
        }
        // isGhHelper, transportOf, sameList
        "X" => {
            let (v, u) = (s(p), s(p));
            let (a, b) = (strs(p), strs(p));
            (format!("{}{}{}", L::is_gh(&v) as u8, match L::transport(&u) { hand::Transport::Https => "h", hand::Transport::Ssh => "s" }, L::same(&a, &b) as u8), 0, 0, 0)
        }
        "P" => {
            let (outs, ok) = folders(p);
            let host = s(p);
            (match L::pick(&outs, &L::oks(&ok), &host) { None => "-".into(), Some(x) => format!("{}/{}/{}", x.folder_at, hex(&x.remote), hex(&x.url)) }, 0, 0, 0)
        }
        "K" => {
            let code = num(p);
            let err = s(p);
            let (t, o) = (flag(p), flag(p));
            (match L::classify(code, &err, t, o) {
                hand::Check::Fine => "ok", hand::Check::Timeout => "timeout", hand::Check::HostkeyChanged => "hostkey-changed", hand::Check::Hostkey => "hostkey",
                hand::Check::Auth => "auth", hand::Check::Network => "network", hand::Check::Missing => "missing", hand::Check::Error => "error",
            }.to_string(), 0, 0, 0)
        }
        "L" => (match L::linux(&s(p)) { None => "-", Some(hand::LinuxCmd::Apt) => "a", Some(hand::LinuxCmd::Dnf) => "d", Some(hand::LinuxCmd::Pacman) => "p", Some(hand::LinuxCmd::Zypper) => "z" }.to_string(), 0, 0, 0),
        // installPlan: platform d/w/l, tool g/h, brew found, winget found, /etc/os-release text (linux git only)
        "I" => {
            let platform = match word(p) { "d" => hand::Platform::Darwin, "w" => hand::Platform::Win32, _ => hand::Platform::Linux };
            let tool = if word(p) == "g" { hand::Tool::Git } else { hand::Tool::Gh };
            let (brew, winget) = (flag(p), flag(p));
            let os = s(p);
            let linux = if platform == hand::Platform::Linux && tool == hand::Tool::Git { L::linux(&os) } else { None };
            let r = L::install(platform, tool, brew, winget, linux);
            (format!("{}/{}", match r.kind { hand::PlanKind::Xcode => "dialog", hand::PlanKind::Terminal => "terminal", hand::PlanKind::Page => "page" }, hex(&r.text)), 0, 0, 0)
        }
        "Y" => (hexlist(&L::agent_keys(&s(p))), 0, 0, 0),
        // readPublicKey: name, is a file, size, text
        "B" => {
            let name = s(p);
            let is_file = flag(p);
            let size = num(p) as u64;
            let text = s(p);
            (if !L::pub_ok(&name) { "-".into() } else { opt_hex(&L::pubkey(is_file, size, &text)) }, 0, 0, 0)
        }
        // ---- smoke cells
        "QH" => {
            let m = num(p) as usize;
            let vals = ["osxkeychain", "/usr/local/bin/git-credential-manager", "\"C:\\\\Program Files\\\\Git\\\\git-credential-wincred.exe\" get", "cache --timeout=3600", "!gh auth git-credential", "libsecret"];
            let out: String = (0..m).map(|i| format!("{}\n", vals[i % vals.len()])).collect();
            run!(n, L::p_https(black_box(&out)))
        }
        "QC" => {
            let (f, m) = (num(p) as usize, num(p) as usize);
            let outs: Vec<String> = (0..f).map(|j| (0..m).map(|i| match i % 4 {
                0 => format!("remote.origin.url https://github.com/u/r{j}-{i}.git\n"),
                1 => format!("remote.up{i}.url git@GitLab.com:g/r{i}.git\n"),
                2 => format!("remote.m{i}.url ssh://git@host-{}.example.com:22/r.git\n", i % 37),
                _ => format!("remote.w{i}.url https://user:tok@dev.azure.com/o/p/_git/r{i}\n"),
            }).collect()).collect();
            let ok = L::oks(&vec![true; f]);
            run!(n, L::p_counts(black_box(&outs), black_box(&ok)))
        }
        "QS" => {
            let m = num(p) as usize;
            let gh: Vec<String> = (0..m).map(|i| format!("ghe-{i:05}.corp.example.com")).collect();
            run!(n, L::p_service(black_box("git.corp.example.com"), black_box(&gh)))
        }
        "QP" => {
            // 50 folders x 40 remote lines; the host is only in the last folder (a non-origin remote, then origin)
            let outs: Vec<String> = (0..50).map(|j| (0..40).map(|i| {
                if j == 49 && i == 30 { "remote.fork.url git@target.example.com:me/r.git\n".to_string() }
                else if j == 49 && i == 35 { "remote.origin.url https://target.example.com/o/r.git\n".to_string() }
                else { format!("remote.r{i}.url https://host-{}.example.com/o/r{j}.git\n", i % 7) }
            }).collect()).collect();
            let ok = L::oks(&vec![true; 50]);
            run!(n, L::p_pick(black_box(&outs), black_box(&ok), black_box("target.example.com")))
        }
        "QK" => {
            let m = num(p) as usize;
            let err: String = (0..m).map(|i| format!("remote: line {i:04} of a long git error output without known words\n")).collect();
            run!(n, L::p_classify(black_box(&err)))
        }
        "QY" => {
            let m = num(p) as usize;
            let out: String = (0..m).map(|i| format!("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI{:08} user{}@host\n", i % 1500, i)).collect();
            run!(n, L::p_agent(black_box(&out)))
        }
        "QL" => {
            let os = "NAME=\"Linux Mint\"\nVERSION=\"21.2 (Victoria)\"\nID=linuxmint\nID_LIKE=\"ubuntu debian\"\nPRETTY_NAME=\"Linux Mint 21.2\"\nVERSION_ID=\"21.2\"\n";
            run!(n, L::p_linux(black_box(os)))
        }
        "QI" => { let mut k = 0usize; run!(n, { k += 1; L::p_install(black_box(k % 2 == 0)) }) }
        "QB" => run!(n, L::p_pubkey(black_box("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIKexampleexampleexampleexampleexampleexample me@laptop\n"))),
        "QA" => {
            let rows = vec![
                hand::AccountIn { login: "octo".into(), active: true, token_source: "keyring".into() },
                hand::AccountIn { login: "bot".into(), active: false, token_source: "GH_TOKEN".into() },
                hand::AccountIn { login: "old".into(), active: false, token_source: "/home/me/.config/gh/hosts.yml".into() },
            ];
            let a = L::accts(&rows);
            run!(n, L::p_gh(black_box(&a)))
        }
        other => panic!("unknown case {other}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(1);
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (answer, time, allocs, peak) = if args[1] == "hand" { case::<HandLane>(&line, n) } else { case::<SolLane>(&line, n) };
        println!("{answer}\t{time}\t{allocs}\t{peak}");
    }
}
