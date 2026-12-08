#![allow(dead_code, unused_imports)]
// LMAP-UL harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Case lines (texts are `x<hex of UTF-8>`, options `-`):
//   A parsed root tokens refresh <id_token>       auth_damaged               -> T / F
//   F ready mtime_ms started_ms                   auth_fresh                 -> T / F
//   C child tree not_started has_i18n <err> x<ko> x<en>   close_success      -> T / F
//   W (same fields)                               cleanup_result_wire        -> G / S<ko>/<en> / F<ko>/<en> / U
//   E x<home> n (x<name> x<value>)*n              account_env                -> <name>=<value>,...
//   P x<home>                                     auth_path                  -> <hex>
//   D x<data_dir> x<id> x<home>                   folder_problem             -> O<hex> / E1 / E2
//   N child tree <err>                            note_failure               -> S / D / G<hex>
//   B x<account> <name> n (x<account> x<message> has_reason hint pid <ko> <en>)*n
//                                                 the blocked text / wire the host builds from the failure rows
// The host side of Lair that the Pruv code leaves out (dictionary text, joins, Map rows) is rebuilt here, the same for
// both lanes: texts render as `ko:<key>` / `en:<key>`, the leftover hint as `...#<pid>`.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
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

fn unhex(w: &str) -> String {
    assert!(w.starts_with('x'), "{w}");
    let h = &w[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn opt(w: &str) -> Option<String> { if w == "-" { None } else { Some(unhex(w)) } }
fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn tf(b: bool) -> String { (if b { "T" } else { "F" }).into() }

// ---- native (harness) types, one surface over hand Rust and both Pruv back ends
#[derive(Clone)]
struct NFail { account: String, message: String, has_reason: bool, hint: u8, pid: i64 } // hint 0 none, 1 unverifiable, 2 leftover
struct NClose { child: bool, tree: bool, not_started: bool, has_i18n: bool, err: Option<String> }

trait Lane {
    type Env;
    type Fails;
    fn env(env: &[(String, String)], home: &str) -> Vec<(String, String)>;
    fn auth_path(home: &str) -> String;
    fn folder(data_dir: &str, id: &str, home: &str) -> u8; // 0 fine, 1 invalid id, 2 mismatch
    fn jwt(v: &str) -> bool;
    fn damaged(parsed: bool, root: bool, tokens: bool, refresh: bool, id: Option<&str>) -> bool;
    fn fresh(ready: bool, mtime: i64, started: i64) -> bool;
    fn close_ok(c: &NClose) -> bool;
    fn wire(c: &NClose, ko: &str, en: &str) -> (u8, String, String); // 0 start-failed, 1 cleanup-failed, 2 unknown, 3 given
    fn failed(parts: &[String]) -> String;
    fn fails(f: &[NFail]) -> Self::Fails;
    fn failed_any(f: &Self::Fails, account: &str) -> bool;
    fn messages(f: &Self::Fails, account: &str) -> Vec<String>;
    fn hints(f: &Self::Fails, account: &str) -> Vec<(u8, i64)>; // 0 unverifiable, 1 leftover
    fn kind(f: &Self::Fails, account: &str) -> u8; // 0 none, 1 unknown, 2 failed
    fn parts(f: &Self::Fails, account: &str) -> Vec<(u8, usize, i64)>; // 0 reason, 1 unknown, 2 unverifiable, 3 leftover
    fn note(child: bool, tree: bool, err: Option<&str>) -> u8; // 0 skip, 1 default message, 2 given
    // perf forms: the work and a checksum, no conversion to native types
    fn envs(env: &[(String, String)]) -> Self::Env;
    fn p_env(e: &Self::Env, home: &str) -> usize;
    fn p_wire(c: &NClose, ko: &str, en: &str) -> usize;
    fn p_failed(parts: &[String]) -> usize;
    fn p_blocked(f: &Self::Fails, account: &str) -> usize;
    fn p_folder(data_dir: &str, id: &str, home: &str) -> usize;
}

struct HandLane;
impl Lane for HandLane {
    type Env = Vec<hand::EnvVar>;
    type Fails = Vec<hand::Failure>;
    fn env(env: &[(String, String)], home: &str) -> Vec<(String, String)> {
        hand::account_env(&Self::envs(env), home).into_iter().map(|e| (e.name, e.value)).collect()
    }
    fn auth_path(home: &str) -> String { hand::auth_path(home) }
    fn folder(d: &str, id: &str, home: &str) -> u8 {
        match hand::folder_problem(d, id, home) { None => 0, Some(hand::FolderErr::InvalidId) => 1, Some(hand::FolderErr::Mismatch) => 2 }
    }
    fn jwt(v: &str) -> bool { hand::is_jwt_three_parts(v) }
    fn damaged(parsed: bool, root: bool, tokens: bool, refresh: bool, id: Option<&str>) -> bool {
        hand::auth_damaged(&hand::AuthShape { parsed, root_object: root, tokens_object: tokens, refresh_is_string: refresh, id_token: id.map(|s| s.to_string()) })
    }
    fn fresh(ready: bool, m: i64, s: i64) -> bool { hand::auth_fresh(ready, m, s) }
    fn close_ok(c: &NClose) -> bool { hand::close_success(&hand_close(c)) }
    fn wire(c: &NClose, ko: &str, en: &str) -> (u8, String, String) {
        let w = hand::cleanup_result_wire(&hand_close(c), ko, en);
        (w.kind as u8, w.reason, w.reason_en)
    }
    fn failed(parts: &[String]) -> String { hand::failed_reason(parts) }
    fn fails(f: &[NFail]) -> Vec<hand::Failure> { f.iter().map(hand_fail).collect() }
    fn failed_any(f: &Vec<hand::Failure>, a: &str) -> bool { hand::cleanup_failed(f, a) }
    fn messages(f: &Vec<hand::Failure>, a: &str) -> Vec<String> { hand::blocked_messages(f, a) }
    fn hints(f: &Vec<hand::Failure>, a: &str) -> Vec<(u8, i64)> { hand::blocked_hints(f, a).into_iter().map(|h| (h.kind as u8, h.pid)).collect() }
    fn kind(f: &Vec<hand::Failure>, a: &str) -> u8 { hand::blocked_kind(f, a) as u8 }
    fn parts(f: &Vec<hand::Failure>, a: &str) -> Vec<(u8, usize, i64)> { hand::blocked_parts(f, a).into_iter().map(|p| (p.kind as u8, p.index, p.pid)).collect() }
    fn note(c: bool, t: bool, e: Option<&str>) -> u8 { hand::note_failure(c, t, e) as u8 }
    fn envs(env: &[(String, String)]) -> Vec<hand::EnvVar> { env.iter().map(|(n, v)| hand::EnvVar { name: n.clone(), value: v.clone() }).collect() }
    fn p_env(e: &Vec<hand::EnvVar>, home: &str) -> usize { hand::account_env(e, home).iter().map(|v| v.name.len() + v.value.len()).sum() }
    fn p_wire(c: &NClose, ko: &str, en: &str) -> usize {
        let w = hand::cleanup_result_wire(&hand_close(c), ko, en);
        w.reason.len() + w.reason_en.len() + w.kind as usize
    }
    fn p_failed(parts: &[String]) -> usize { hand::failed_reason(parts).len() }
    fn p_blocked(f: &Vec<hand::Failure>, a: &str) -> usize {
        hand::blocked_messages(f, a).len() + hand::blocked_hints(f, a).len() + hand::blocked_parts(f, a).len()
            + hand::blocked_kind(f, a) as usize + hand::cleanup_failed(f, a) as usize
    }
    fn p_folder(d: &str, id: &str, home: &str) -> usize { hand::folder_problem(d, id, home).map_or(7, |e| e as usize) }
}
fn hand_close(c: &NClose) -> hand::CloseResult {
    hand::CloseResult { child_done: c.child, tree_gone: c.tree, not_started: c.not_started, has_i18n: c.has_i18n, cleanup_error: c.err.clone() }
}
fn hand_fail(f: &NFail) -> hand::Failure {
    hand::Failure { account: f.account.clone(), message: f.message.clone(), has_reason: f.has_reason,
        hint: match f.hint { 0 => None, 1 => Some(hand::HintKind::Unverifiable), _ => Some(hand::HintKind::Leftover) }, pid: f.pid }
}

struct SolLane;
#[cfg(not(llvm))]
mod sol_lane {
    use super::*;
    fn close(c: &NClose) -> sol::CloseResult {
        sol::CloseResult { child_done: c.child, tree_gone: c.tree, not_started: c.not_started, has_i18n: c.has_i18n, cleanup_error: c.err.clone() }
    }
    fn fail(f: &NFail) -> sol::Failure {
        sol::Failure { account: f.account.clone(), message: f.message.clone(), has_reason: f.has_reason,
            hint: match f.hint { 0 => None, 1 => Some(sol::HintKind::Unverifiable), _ => Some(sol::HintKind::Leftover) }, pid: f.pid }
    }
    impl Lane for SolLane {
        type Env = Vec<sol::EnvVar>;
        type Fails = Vec<sol::Failure>;
        fn env(env: &[(String, String)], home: &str) -> Vec<(String, String)> {
            sol::account_env(&Self::envs(env), home).into_iter().map(|e| (e.name, e.value)).collect()
        }
        fn auth_path(home: &str) -> String { sol::auth_path(home) }
        fn folder(d: &str, id: &str, home: &str) -> u8 {
            match sol::folder_problem(d, id, home) { None => 0, Some(sol::FolderErr::InvalidId) => 1, Some(sol::FolderErr::Mismatch) => 2 }
        }
        fn jwt(v: &str) -> bool { sol::is_jwt_three_parts(v) }
        fn damaged(parsed: bool, root: bool, tokens: bool, refresh: bool, id: Option<&str>) -> bool {
            sol::auth_damaged(&sol::AuthShape { parsed, root_object: root, tokens_object: tokens, refresh_is_string: refresh, id_token: id.map(|s| s.to_string()) })
        }
        fn fresh(ready: bool, m: i64, s: i64) -> bool { sol::auth_fresh(ready, m, s) }
        fn close_ok(c: &NClose) -> bool { sol::close_success(&close(c)) }
        fn wire(c: &NClose, ko: &str, en: &str) -> (u8, String, String) {
            let w = sol::cleanup_result_wire(&close(c), ko, en);
            (w.kind as u8, w.reason, w.reason_en)
        }
        fn failed(parts: &[String]) -> String { sol::failed_reason(&parts.to_vec()) }
        fn fails(f: &[NFail]) -> Vec<sol::Failure> { f.iter().map(fail).collect() }
        fn failed_any(f: &Vec<sol::Failure>, a: &str) -> bool { sol::cleanup_failed(f, a) }
        fn messages(f: &Vec<sol::Failure>, a: &str) -> Vec<String> { sol::blocked_messages(f, a) }
        fn hints(f: &Vec<sol::Failure>, a: &str) -> Vec<(u8, i64)> { sol::blocked_hints(f, a).into_iter().map(|h| (h.kind as u8, h.pid)).collect() }
        fn kind(f: &Vec<sol::Failure>, a: &str) -> u8 { sol::blocked_kind(f, a) as u8 }
        fn parts(f: &Vec<sol::Failure>, a: &str) -> Vec<(u8, usize, i64)> { sol::blocked_parts(f, a).into_iter().map(|p| (p.kind as u8, p.index, p.pid)).collect() }
        fn note(c: bool, t: bool, e: Option<&str>) -> u8 { sol::note_failure(c, t, &e.map(|s| s.to_string())) as u8 }
        fn envs(env: &[(String, String)]) -> Vec<sol::EnvVar> { env.iter().map(|(n, v)| sol::EnvVar { name: n.clone(), value: v.clone() }).collect() }
        fn p_env(e: &Vec<sol::EnvVar>, home: &str) -> usize { sol::account_env(e, home).iter().map(|v| v.name.len() + v.value.len()).sum() }
        fn p_wire(c: &NClose, ko: &str, en: &str) -> usize {
            let w = sol::cleanup_result_wire(&close(c), ko, en);
            w.reason.len() + w.reason_en.len() + w.kind as usize
        }
        fn p_failed(parts: &[String]) -> usize { sol::failed_reason(&parts.to_vec()).len() }
        fn p_blocked(f: &Vec<sol::Failure>, a: &str) -> usize {
            sol::blocked_messages(f, a).len() + sol::blocked_hints(f, a).len() + sol::blocked_parts(f, a).len()
                + sol::blocked_kind(f, a) as usize + sol::cleanup_failed(f, a) as usize
        }
        fn p_folder(d: &str, id: &str, home: &str) -> usize { sol::folder_problem(d, id, home).map_or(7, |e| e as usize) }
    }
}
#[cfg(llvm)]
mod sol_lane {
    use super::*;
    use crate::sol::{self, pruv_elements as pe, pruv_owned::PruvOwned};
    fn hk(k: &pe::HintKind) -> u8 { match k { pe::HintKind::Unverifiable => 0, pe::HintKind::Leftover => 1 } }
    fn pk(k: &pe::PartKind) -> u8 { match k { pe::PartKind::Reason => 0, pe::PartKind::Unknown => 1, pe::PartKind::Unverifiable => 2, pe::PartKind::Leftover => 3 } }
    fn wk(k: &pe::WireKind) -> u8 { match k { pe::WireKind::StartFailed => 0, pe::WireKind::CleanupFailed => 1, pe::WireKind::Unknown => 2, pe::WireKind::Given => 3 } }
    fn own(t: &PruvOwned<u8>) -> String { String::from_utf8(t.as_slice().to_vec()).unwrap() }
    fn ostr(s: &str) -> PruvOwned<u8> { PruvOwned::from_slice(s.as_bytes()) }
    fn close(c: &NClose) -> pe::CloseResult {
        pe::CloseResult { child_done: c.child, tree_gone: c.tree, not_started: c.not_started, has_i18n: c.has_i18n,
            cleanup_error: match &c.err { Some(e) => pe::PruvOption::Some(ostr(e)), None => pe::PruvOption::None } }
    }
    fn fail(f: &NFail) -> pe::Failure {
        pe::Failure { account: ostr(&f.account), message: ostr(&f.message), has_reason: f.has_reason,
            hint: match f.hint { 0 => pe::PruvOption::None, 1 => pe::PruvOption::Some(pe::HintKind::Unverifiable), _ => pe::PruvOption::Some(pe::HintKind::Leftover) }, pid: f.pid }
    }
    fn owned<T: pe_element::Elem>(v: Vec<T>) -> PruvOwned<T> { let mut o = PruvOwned::with_capacity(v.len()); for x in v { o.push(x); } o }
    mod pe_element { pub trait Elem: crate::sol::pruv_owned::PruvElement {} impl<T: crate::sol::pruv_owned::PruvElement> Elem for T {} }
    impl Lane for SolLane {
        type Env = PruvOwned<pe::EnvVar>;
        type Fails = PruvOwned<pe::Failure>;
        fn env(env: &[(String, String)], home: &str) -> Vec<(String, String)> {
            sol::account_env(&Self::envs(env), home).as_slice().iter().map(|e| (own(&e.name), own(&e.value))).collect()
        }
        fn auth_path(home: &str) -> String { own(&sol::auth_path(home)) }
        fn folder(d: &str, id: &str, home: &str) -> u8 {
            match sol::folder_problem(d, id, home) { None => 0, Some(sol::FolderErr::InvalidId) => 1, Some(sol::FolderErr::Mismatch) => 2 }
        }
        fn jwt(v: &str) -> bool { sol::is_jwt_three_parts(v) }
        fn damaged(parsed: bool, root: bool, tokens: bool, refresh: bool, id: Option<&str>) -> bool {
            sol::auth_damaged(&pe::AuthShape { parsed, root_object: root, tokens_object: tokens, refresh_is_string: refresh,
                id_token: match id { Some(s) => pe::PruvOption::Some(ostr(s)), None => pe::PruvOption::None } })
        }
        fn fresh(ready: bool, m: i64, s: i64) -> bool { sol::auth_fresh(ready, m, s) }
        fn close_ok(c: &NClose) -> bool { sol::close_success(&close(c)) }
        fn wire(c: &NClose, ko: &str, en: &str) -> (u8, String, String) {
            let w = sol::cleanup_result_wire(&close(c), ko, en);
            (wk(&w.kind), own(&w.reason), own(&w.reason_en))
        }
        fn failed(parts: &[String]) -> String { own(&sol::failed_reason(parts)) }
        fn fails(f: &[NFail]) -> PruvOwned<pe::Failure> { owned(f.iter().map(fail).collect()) }
        fn failed_any(f: &PruvOwned<pe::Failure>, a: &str) -> bool { sol::cleanup_failed(f, a) }
        fn messages(f: &PruvOwned<pe::Failure>, a: &str) -> Vec<String> { sol::blocked_messages(f, a) }
        fn hints(f: &PruvOwned<pe::Failure>, a: &str) -> Vec<(u8, i64)> { sol::blocked_hints(f, a).as_slice().iter().map(|h| (hk(&h.kind), h.pid)).collect() }
        fn kind(f: &PruvOwned<pe::Failure>, a: &str) -> u8 { sol::blocked_kind(f, a) as u8 }
        fn parts(f: &PruvOwned<pe::Failure>, a: &str) -> Vec<(u8, usize, i64)> { sol::blocked_parts(f, a).as_slice().iter().map(|p| (pk(&p.kind), p.index, p.pid)).collect() }
        fn note(c: bool, t: bool, e: Option<&str>) -> u8 { sol::note_failure(c, t, &e.map(|s| s.to_string())) as u8 }
        fn envs(env: &[(String, String)]) -> PruvOwned<pe::EnvVar> { owned(env.iter().map(|(n, v)| pe::EnvVar { name: ostr(n), value: ostr(v) }).collect()) }
        fn p_env(e: &PruvOwned<pe::EnvVar>, home: &str) -> usize { sol::account_env(e, home).as_slice().iter().map(|v| v.name.len() + v.value.len()).sum() }
        fn p_wire(c: &NClose, ko: &str, en: &str) -> usize {
            let w = sol::cleanup_result_wire(&close(c), ko, en);
            w.reason.len() + w.reason_en.len() + wk(&w.kind) as usize
        }
        fn p_failed(parts: &[String]) -> usize { sol::failed_reason(parts).len() }
        fn p_blocked(f: &PruvOwned<pe::Failure>, a: &str) -> usize {
            sol::blocked_messages(f, a).len() + sol::blocked_hints(f, a).len() + sol::blocked_parts(f, a).len()
                + sol::blocked_kind(f, a) as usize + sol::cleanup_failed(f, a) as usize
        }
        fn p_folder(d: &str, id: &str, home: &str) -> usize { sol::folder_problem(d, id, home).map_or(7, |e| e as usize) }
    }
}

// ---- cases
const UNVERIFIABLE: &str = "wireEngine.account.cleanupUnverifiable";
const LEFTOVER: &str = "wireEngine.account.cleanupLeftover";
const UNKNOWN: &str = "wireEngine.account.cleanupUnknown";
fn hint_text(lang: &str, kind: u8, pid: i64) -> String {
    if kind == 0 { format!("{lang}:{UNVERIFIABLE}") } else { format!("{lang}:{LEFTOVER}#{pid}") }
}

fn blocked<L: Lane>(w: &[&str]) -> String {
    let account = unhex(w[1]);
    let name = opt(w[2]);
    let n: usize = w[3].parse().unwrap();
    let mut rows = Vec::new();
    let (mut ko, mut en) = (Vec::new(), Vec::new());
    for k in 0..n {
        let r = &w[4 + 7 * k..11 + 7 * k];
        rows.push(NFail { account: unhex(r[0]), message: unhex(r[1]), has_reason: r[2] == "1", hint: r[3].parse().unwrap(), pid: r[4].parse().unwrap() });
        ko.push(opt(r[5]).unwrap_or_default());
        en.push(opt(r[6]).unwrap_or_default());
    }
    let f = L::fails(&rows);
    let failed = tf(L::failed_any(&f, &account));
    let messages = L::messages(&f, &account);
    let hints = L::hints(&f, &account);
    let text = if messages.is_empty() { "N".to_string() } else {
        let mut all = messages.clone();
        for &(k, pid) in &hints { all.push(hint_text("ko", k, pid)); }
        format!("T{}", hex(&all.join(" ")))
    };
    let wire = |name: &Option<String>| -> String {
        match L::kind(&f, &account) {
            0 => "N".into(),
            1 => match name { None => "U".into(), Some(n) => format!("UN{}", hex(n)) },
            _ => {
                let (mut pk, mut pe) = (Vec::new(), Vec::new());
                for (kind, index, pid) in L::parts(&f, &account) {
                    match kind {
                        0 => { pk.push(ko[index].clone()); pe.push(en[index].clone()); }
                        1 => { pk.push(format!("ko:{UNKNOWN}")); pe.push(format!("en:{UNKNOWN}")); }
                        2 => { pk.push(hint_text("ko", 0, 0)); pe.push(hint_text("en", 0, 0)); }
                        _ => { pk.push(hint_text("ko", 1, pid)); pe.push(hint_text("en", 1, pid)); }
                    }
                }
                let tail = match name { None => String::new(), Some(n) => format!("N{}", hex(n)) };
                format!("F{}/{}{}", hex(&L::failed(&pk)), hex(&L::failed(&pe)), tail)
            }
        }
    };
    format!("{failed},{text},{},{}", wire(&None), wire(&name))
}

fn close_of(w: &[&str]) -> NClose {
    NClose { child: w[1] == "1", tree: w[2] == "1", not_started: w[3] == "1", has_i18n: w[4] == "1", err: opt(w[5]) }
}

fn case<L: Lane>(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "A" => tf(L::damaged(w[1] == "1", w[2] == "1", w[3] == "1", w[4] == "1", opt(w[5]).as_deref())),
        "F" => tf(L::fresh(w[1] == "1", w[2].parse().unwrap(), w[3].parse().unwrap())),
        "C" => tf(L::close_ok(&close_of(&w))),
        "W" => {
            let c = close_of(&w);
            let (kind, reason, en) = L::wire(&c, &unhex(w[6]), &unhex(w[7]));
            match kind { 0 => format!("S{}/{}", hex(&reason), hex(&en)), 1 => format!("F{}/{}", hex(&reason), hex(&en)), 2 => "U".into(), _ => "G".into() }
        }
        "E" => {
            let n: usize = w[2].parse().unwrap();
            let env: Vec<(String, String)> = (0..n).map(|k| (unhex(w[3 + 2 * k]), unhex(w[4 + 2 * k]))).collect();
            L::env(&env, &unhex(w[1])).iter().map(|(a, b)| format!("{}={}", hex(a), hex(b))).collect::<Vec<_>>().join(",")
        }
        "P" => hex(&L::auth_path(&unhex(w[1]))),
        "D" => {
            let (d, id, home) = (unhex(w[1]), unhex(w[2]), unhex(w[3]));
            match L::folder(&d, &id, &home) { 0 => format!("O{}", hex(&home)), 1 => "E1".into(), _ => "E2".into() }
        }
        "N" => {
            let err = opt(w[3]);
            match L::note(w[1] == "1", w[2] == "1", err.as_deref()) { 0 => "S".into(), 1 => "D".into(), _ => format!("G{}", hex(&err.unwrap())) }
        }
        "B" => blocked::<L>(&w),
        _ => panic!("case kind {}", w[0]),
    }
}

// ---- perf (smoke)
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
const CH: [&str; 10] = ["가", "나", "계", "정", "a", "B", "c", "1", "_", "-"];
fn text(s: &mut u64, len: usize) -> String { (0..len).map(|_| CH[pick(s, CH.len())]).collect() }

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// one round = `calls` calls of f; lane rows are printed by the runner (alternating hand / pruv per round)
fn round(calls: usize, f: &dyn Fn(usize) -> usize) -> (u128, usize, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let t0 = Instant::now();
    let mut sum = 0usize;
    for k in 0..calls { sum = sum.wrapping_add(black_box(f(k))); }
    (t0.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline, sum)
}

fn cell(name: &str, calls: usize, rounds: usize, hand: &dyn Fn(usize) -> usize, sol: &dyn Fn(usize) -> usize) {
    black_box(round(calls, hand)); black_box(round(calls, sol));
    let (mut th, mut ts) = (Vec::new(), Vec::new());
    let (mut ah, mut as_, mut ph, mut ps, mut ch, mut cs) = (0, 0, 0, 0, 0, 0);
    for _ in 0..rounds {
        let (t, a, p, c) = round(calls, hand); th.push(t); ah = a; ph = p; ch = c;
        let (t, a, p, c) = round(calls, sol); ts.push(t); as_ = a; ps = p; cs = c;
    }
    println!("{{\"cell\":\"{name}\",\"n\":{calls},\"hand_ns\":{},\"pruv_ns\":{},\"hand_allocs\":{ah},\"pruv_allocs\":{as_},\"hand_peak\":{ph},\"pruv_peak\":{ps},\"check\":\"{}\"}}",
        median(th), median(ts), if ch == cs { "same" } else { "DIFFERS" });
}

fn perf(rounds: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    // env_M: a 60-variable env, 8 of them stripped / session markers, 20000 calls
    let mut env: Vec<(String, String)> = (0..52).map(|k| (format!("VAR_{k}"), text(&mut s, 20))).collect();
    for n in ["CODEX_HOME", "openai_api_key", "LAIR_SESSION_ID", "LAIR_DELEG_X", "CODEX_THREAD_ID", "CODEX_API_KEY", "Codex_Access_Token", "LAIR_PARENT_SESSION_ID"] { env.push((n.to_string(), text(&mut s, 12))); }
    let he = HandLane::envs(&env);
    let se = SolLane::envs(&env);
    let home = "/Users/x/.lair/engine-homes/codex/acc_0123456789abcdef";
    cell("env_M", 20000, rounds, &|_| HandLane::p_env(&he, home), &|_| SolLane::p_env(&se, home));
    // wire_M: a reason of 2000 characters (Korean + ASCII), 20000 calls; the cap cuts it to 500 units
    let long = text(&mut s, 2000);
    let c = NClose { child: false, tree: false, not_started: false, has_i18n: false, err: Some(long.clone()) };
    cell("wire_M", 20000, rounds, &|_| HandLane::p_wire(&c, "", ""), &|_| SolLane::p_wire(&c, "", ""));
    let short = NClose { child: false, tree: false, not_started: false, has_i18n: false, err: Some("spawn failed".into()) };
    cell("wire_tiny", 200000, rounds, &|_| HandLane::p_wire(&short, "", ""), &|_| SolLane::p_wire(&short, "", ""));
    // failed_reason (tiny): five 300-char parts, the cap cuts the second
    let parts: Vec<String> = (0..5).map(|_| text(&mut s, 300)).collect();
    cell("failed_tiny", 20000, rounds, &|_| HandLane::p_failed(&parts), &|_| SolLane::p_failed(&parts));
    // blocked: M = 2000 failure rows over 50 accounts, L = 20000 rows, 2000 calls (hint / reason rows mixed)
    for (name, rows) in [("blocked_M", 2000usize), ("blocked_L", 20000)] {
        let fails: Vec<NFail> = (0..rows).map(|k| NFail { account: format!("acc_{:04}", k % 50), message: text(&mut s, 40), has_reason: k % 2 == 0,
            hint: [0u8, 1, 2, 0, 2, 0, 1, 2][k % 8], pid: 1000 + (k % 7) as i64 }).collect();
        let hf = HandLane::fails(&fails);
        let sf = SolLane::fails(&fails);
        let accounts: Vec<String> = (0..50).map(|k| format!("acc_{k:04}")).collect();
        cell(name, 2000, rounds, &|k| HandLane::p_blocked(&hf, &accounts[k % 50]), &|k| SolLane::p_blocked(&sf, &accounts[k % 50]));
    }
    // folder (tiny): data dir of 47 chars
    let data = "/Users/someone/Library/Application Support/Lair";
    let id = "acc_0123456789abcdef";
    let h = format!("{data}/engine-homes/codex/{id}");
    cell("folder_tiny", 200000, rounds, &|_| HandLane::p_folder(data, id, &h), &|_| SolLane::p_folder(data, id, &h));
    // jwt_M: a 1200-char three-part token, 200000 calls
    let tok = format!("{}.{}.{}", "a".repeat(40), "b".repeat(900), "c".repeat(256));
    cell("jwt_M", 200000, rounds, &|_| HandLane::jwt(&tok) as usize, &|_| SolLane::jwt(&tok) as usize);
    // damaged_tiny: the shape verdict with a 3-part id_token of 40 chars
    let small = "aaaa.bbbbbbbb.cccccccccccc";
    cell("damaged_tiny", 200000, rounds, &|_| HandLane::damaged(true, true, true, true, Some(small)) as usize, &|_| SolLane::damaged(true, true, true, true, Some(small)) as usize);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let t = std::fs::read_to_string(&args[2]).unwrap();
            for line in t.lines() { println!("{}|{}", case::<HandLane>(line), case::<SolLane>(line)); }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
