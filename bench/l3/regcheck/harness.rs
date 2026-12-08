#![allow(dead_code, unused_imports)]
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
fn num(p: &mut Words) -> usize { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn opt(p: &mut Words) -> Option<String> {
    let token = word(p);
    token.strip_prefix('x').map(unhex)
}
fn rows<T>(p: &mut Words, mut read: impl FnMut(&mut Words) -> T) -> Vec<T> {
    (0..num(p)).map(|_| read(p)).collect()
}
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn show_index(v: Option<usize>) -> String { v.map(|i| i.to_string()).unwrap_or_else(|| "-".into()) }
fn indices(v: &[usize]) -> String { v.iter().map(usize::to_string).collect::<Vec<_>>().join(",") }
fn opt_i64(p: &mut Words) -> Option<i64> { word(p).parse().ok() }
fn opt_hex(s: Option<String>) -> String { s.as_deref().map(hex).unwrap_or_else(|| "-".into()) }

mod native {
    pub fn text(s: String) -> String { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
    pub fn slice<T>(s: &Vec<T>) -> &[T] { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::pruv_owned::{PruvOwned, PruvElement, PruvText};
    pub fn text(s: String) -> PruvText { PruvOwned::from_str(&s) }
    pub fn vec<T: PruvElement>(s: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(s.len());
        for row in s { out.push(row); }
        out
    }
    pub fn slice<T>(s: &PruvOwned<T>) -> &[T] { s.as_slice() }
}
#[cfg(not(llvm))]
use native as abi;

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            // JSON value tokens: A absent, N null, T<hex> text, I<n> safe integer, F other number, Y true, Z false, O object, L text list, X other
            macro_rules! jv {
                ($p:expr) => {{
                    let token = word($p);
                    let (head, rest) = token.split_at(1);
                    match head {
                        "A" => rec::JVal::Absent, "N" => rec::JVal::Null, "T" => rec::JVal::Text($conv::text(unhex(rest))),
                        "I" => rec::JVal::Num(rest.parse().unwrap()), "F" => rec::JVal::NumOther, "Y" => rec::JVal::BoolT,
                        "Z" => rec::JVal::BoolF, "O" => rec::JVal::Obj, "L" => rec::JVal::TextList, "X" => rec::JVal::Other,
                        _ => panic!("bad token {token}"),
                    }
                }};
            }
            macro_rules! read_dev {
                ($p:expr) => { rec::DevIn {
                    is_obj: flag($p), id: jv!($p), name: jv!($p), kind: jv!($p), os: jv!($p), app_version: jv!($p), key_hash: jv!($p),
                    permission: jv!($p), registered_at: jv!($p), identity: jv!($p), tunnel: jv!($p), via: jv!($p), admission: jv!($p),
                    revoked_at: jv!($p), web_origin: jv!($p), web_origin_id: jv!($p), person_id: jv!($p),
                    web_cred: jv!($p), wc_version: jv!($p), wc_mode: jv!($p), wc_expires: jv!($p),
                    sign_in: jv!($p), si_keys_ok: flag($p), si_issuer: jv!($p), si_subject: jv!($p),
                } };
            }
            macro_rules! read_access {
                ($p:expr) => { rec::AccessIn { owner: num($p), is_obj: flag($p), keys_ok: flag($p), project_id: jv!($p), role: jv!($p), run: jv!($p), granted_at: jv!($p) } };
            }
            macro_rules! read_person {
                ($p:expr) => { rec::PersonIn {
                    is_obj: flag($p), keys_ok: flag($p), id: jv!($p), name: jv!($p), generation: jv!($p), access_list: flag($p),
                    created_at: jv!($p), removed_at: jv!($p),
                    identity: jv!($p), id_keys_ok: flag($p), id_issuer: jv!($p), id_subject: jv!($p), id_email: jv!($p), id_bound_at: jv!($p),
                } };
            }
            macro_rules! read_invite {
                ($p:expr) => { rec::InviteIn {
                    is_obj: flag($p), keys_ok: flag($p), id: jv!($p), code_hash: jv!($p), name: jv!($p), project_id: jv!($p), role: jv!($p),
                    person_id: jv!($p), created_at: jv!($p), expires_at: jv!($p), used_at: jv!($p), used_by: jv!($p), revoked_at: jv!($p),
                } };
            }
            macro_rules! read_reissue {
                ($p:expr) => { rec::ReissueIn { is_obj: flag($p), request_id: jv!($p), content_hash: jv!($p), device_id: jv!($p), kind: jv!($p), expires_at: jv!($p) } };
            }
            macro_rules! read_spent {
                ($p:expr) => { rec::SpentIn { is_obj: flag($p), request_id: jv!($p), until: jv!($p) } };
            }
            macro_rules! read_target {
                ($p:expr) => { rec::TargetIn { owner: num($p), known_key: flag($p), value: jv!($p) } };
            }
            macro_rules! read_detail {
                ($p:expr) => { rec::DetailIn { owner: num($p), value: jv!($p) } };
            }
            macro_rules! read_audit {
                ($p:expr) => { rec::AuditIn {
                    is_obj: flag($p), v: jv!($p), source: jv!($p), keys_ok: flag($p), id: jv!($p), category: jv!($p), action: jv!($p),
                    actor: jv!($p), actor_keys: num($p), actor_kind: jv!($p), actor_device: jv!($p), actor_person: jv!($p), actor_via: jv!($p),
                    target: jv!($p), detail: jv!($p), at: jv!($p),
                } };
            }
            fn label(e: Option<$api::Bad>) -> String { e.map(|b| format!("{b:?}")).unwrap_or_else(|| "-".into()) }
            match word(&mut p) {
                "iso_time_ok" => {
                    let t = s(&mut p);
                    run!(n, $api::iso_time_ok(black_box(&t)), |v| u8::from(v).to_string())
                }
                "uuid_ok" => {
                    let t = s(&mut p);
                    run!(n, $api::uuid_ok(black_box(&t)), |v| u8::from(v).to_string())
                }
                "hex64_ok" => {
                    let t = s(&mut p);
                    run!(n, $api::hex64_ok(black_box(&t)), |v| u8::from(v).to_string())
                }
                "id_text_ok" => {
                    let t = s(&mut p);
                    run!(n, $api::id_text_ok(black_box(&t)), |v| u8::from(v).to_string())
                }
                "text_ok" => {
                    let max = num(&mut p);
                    let t = s(&mut p);
                    run!(n, $api::text_ok(black_box(&t), black_box(max)), |v| u8::from(v).to_string())
                }
                "action_ok" => {
                    let c = s(&mut p);
                    let a = s(&mut p);
                    run!(n, $api::action_ok(black_box(&c), black_box(&a)), |v| u8::from(v).to_string())
                }
                "check_device" => {
                    let d = read_dev!(&mut p);
                    run!(n, $api::check_device(black_box(&d)), |v| if v.err.is_some() { format!("{};000", label(v.err)) } else { format!("-;{}{}{}", u8::from(v.admission), u8::from(v.web_origin), u8::from(v.web_origin_id)) })
                }
                "check_person" => {
                    let person = read_person!(&mut p);
                    let access = $conv::vec(rows(&mut p, |p| read_access!(p)));
                    run!(n, $api::check_person(black_box(&person), black_box(&access)), |v| label(v))
                }
                "access_runs" => {
                    let access = $conv::vec(rows(&mut p, |p| read_access!(p)));
                    run!(n, $api::access_runs(black_box(&access)), |v|
                        $conv::slice(&v).iter().map(|&b| if b { '1' } else { '0' }).collect::<String>())
                }
                "check_invite" => {
                    let i = read_invite!(&mut p);
                    run!(n, $api::check_invite(black_box(&i)), |v| label(v))
                }
                "check_reissue" => {
                    let r = read_reissue!(&mut p);
                    run!(n, $api::check_reissue(black_box(&r)), |v| label(v))
                }
                "check_spent" => {
                    let r = read_spent!(&mut p);
                    run!(n, $api::check_spent(black_box(&r)), |v| label(v))
                }
                "check_audit_event" => {
                    let e = read_audit!(&mut p);
                    let targets = $conv::vec(rows(&mut p, |p| read_target!(p)));
                    let details = $conv::vec(rows(&mut p, |p| read_detail!(p)));
                    run!(n, $api::check_audit_event(black_box(&e), black_box(&targets), black_box(&details)), |v| label(v))
                }
                "check_registry" => {
                    let reg = rec::RegIn {
                        is_obj: flag(&mut p), version: jv!(&mut p), reissue_list: flag(&mut p), devices_list: flag(&mut p),
                        outbox: match num(&mut p) { 0 => rec::OutboxState::Absent, 1 => rec::OutboxState::NotList, _ => rec::OutboxState::List },
                        spent_list: flag(&mut p), has_people: flag(&mut p), has_invites: flag(&mut p), people_list: flag(&mut p),
                        invites_list: flag(&mut p), policy: jv!(&mut p),
                    };
                    let devices = $conv::vec(rows(&mut p, |p| read_dev!(p)));
                    let outbox = $conv::vec(rows(&mut p, |p| read_audit!(p)));
                    let reissue = $conv::vec(rows(&mut p, |p| read_reissue!(p)));
                    let spent_rows = $conv::vec(rows(&mut p, |p| read_spent!(p)));
                    let people = $conv::vec(rows(&mut p, |p| read_person!(p)));
                    let invites = $conv::vec(rows(&mut p, |p| read_invite!(p)));
                    let access = $conv::vec(rows(&mut p, |p| read_access!(p)));
                    let targets = $conv::vec(rows(&mut p, |p| read_target!(p)));
                    let details = $conv::vec(rows(&mut p, |p| read_detail!(p)));
                    run!(n, $api::check_registry(black_box(&reg), black_box(&devices), black_box(&outbox), black_box(&reissue), black_box(&spent_rows),
                        black_box(&people), black_box(&invites), black_box(&access), black_box(&targets), black_box(&details)), |v| label(v))
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, native);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, abi);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(1);
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let f = if args[1] == "hand" { hand_case } else { sol_case };
        let (answer, time, allocs, peak) = f(&line, n);
        println!("{answer}\t{time}\t{allocs}\t{peak}");
    }
}
