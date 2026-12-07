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
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
    pub fn output(s: String) -> String { s }
    pub fn index(s: &Option<usize>) -> Option<usize> { *s }
    pub fn index_out(s: Option<usize>) -> Option<usize> { s }
    pub fn slice<T>(s: &Vec<T>) -> &[T] { s }
    pub fn text_out(s: Option<String>) -> Option<String> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement}};
    pub fn text(s: String) -> PruvOwned<u8> { PruvOwned::from_str(&s) }
    pub fn option<T>(s: Option<T>) -> PruvOption<T> {
        match s { None => PruvOption::None, Some(v) => PruvOption::Some(v) }
    }
    pub fn vec<T: PruvElement>(s: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(s.len());
        for row in s { out.push(row); }
        out
    }
    pub fn output(s: PruvOwned<u8>) -> String { s.into_string().unwrap() }
    pub fn index(s: &PruvOption<usize>) -> &PruvOption<usize> { s }
    pub fn index_out(s: PruvOption<usize>) -> Option<usize> {
        match s { PruvOption::None => None, PruvOption::Some(v) => Some(v) }
    }
    pub fn slice<T>(s: &PruvOwned<T>) -> &[T] { s.as_slice() }
    pub fn text_out(s: PruvOption<PruvOwned<u8>>) -> Option<String> {
        match s { PruvOption::None => None, PruvOption::Some(v) => Some(v.into_string().unwrap()) }
    }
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
            macro_rules! state_label {
                ($s:expr) => { match $s { rec::InviteState::Used => "Used", rec::InviteState::Revoked => "Revoked", rec::InviteState::Expired => "Expired", rec::InviteState::Open => "Open" } };
            }
            macro_rules! read_invite {
                ($p:expr) => { rec::Invite {
                    used_at: $conv::option(opt($p).map($conv::text)), revoked_at: $conv::option(opt($p).map($conv::text)),
                    expires_at: $conv::text(s($p)),
                } };
            }
            macro_rules! tunnel {
                ($p:expr) => { match word($p) { "-" => None, "0" => Some(rec::Tunnel::Tailscale), _ => Some(rec::Tunnel::Cloudflare) } };
            }
            match word(&mut p) {
                "outbox_full" => {
                    let count = num(&mut p);
                    run!(n, $api::outbox_full(black_box(count)), |v| u8::from(v).to_string())
                }
                "device_actor" => {
                    let id = opt(&mut p);
                    run!(n, $api::device_actor(black_box(&id)), |v| format!("{v:?}"))
                }
                "code" => {
                    let length = num(&mut p);
                    let bytes: Vec<u8> = rows(&mut p, |p| num(p) as u8);
                    run!(n, $api::code_from_bytes(black_box(&bytes), black_box(length)), |v| hex(&$conv::output(v)))
                }
                "disk_version" => {
                    let version: i64 = word(&mut p).parse().unwrap();
                    let policy_active = flag(&mut p);
                    let (people, invites) = (num(&mut p), num(&mut p));
                    let (any_identity, any_sign_in) = (flag(&mut p), flag(&mut p));
                    run!(n, $api::disk_version(black_box($api::RegFlags { version, policy_active, people, invites, any_identity, any_sign_in })),
                         |v| format!("{v:?}"))
                }
                "invite_state" => {
                    let now: i64 = word(&mut p).parse().unwrap();
                    let invite = read_invite!(&mut p);
                    run!(n, $api::invite_state(black_box(&invite), black_box(now)), |v| format!("{v:?}"))
                }
                "invite_states" => {
                    let now: i64 = word(&mut p).parse().unwrap();
                    let invites = $conv::vec(rows(&mut p, |p| read_invite!(p)));
                    run!(n, $api::invite_states(black_box(&invites), black_box(now)),
                         |v| $conv::slice(&v).iter().map(|r| state_label!(r.state)).collect::<Vec<_>>().join(","))
                }
                "prune" => {
                    let now: i64 = word(&mut p).parse().unwrap();
                    let devices = $conv::vec(rows(&mut p, |p| rec::Dev { revoked_at: $conv::option(opt(p).map($conv::text)) }));
                    let invites = $conv::vec(rows(&mut p, |p| read_invite!(p)));
                    let people = $conv::vec(rows(&mut p, |p| rec::Person { removed_at: $conv::option(opt(p).map($conv::text)) }));
                    run!(n, $api::prune(black_box(&devices), black_box(&invites), black_box(&people), black_box(now)),
                         |v| format!("{};{};{};{}", u8::from(v.changed), indices($conv::slice(&v.devices)),
                                     indices($conv::slice(&v.invites)), indices($conv::slice(&v.people))))
                }
                "person_view" => {
                    let id = $conv::text(s(&mut p));
                    let has_identity = flag(&mut p);
                    let subject = $conv::text(s(&mut p));
                    let access = $conv::vec(rows(&mut p, |p| rec::Access {
                        role: if flag(p) { rec::Role::Viewer } else { rec::Role::Editor }, run: flag(p),
                    }));
                    let devices = $conv::vec(rows(&mut p, |p| rec::DevSeen {
                        person_id: $conv::option(opt(p).map($conv::text)), revoked: flag(p),
                        last_seen: $conv::option(opt(p).map($conv::text)),
                    }));
                    let person = rec::PersonIn { id, access, has_identity, subject };
                    run!(n, $api::person_view(black_box(&person), black_box(&devices)), |v|
                        format!("{};{};{};{}", indices($conv::slice(&v.devices)), show_index($conv::index_out(v.last_seen)),
                                $conv::slice(&v.runs).iter().map(|&b| if b {'1'} else {'0'}).collect::<String>(),
                                opt_hex($conv::text_out(v.subject_tail))))
                }
                "device_pick" => {
                    let admission = flag(&mut p);
                    let web_credential = flag(&mut p);
                    let web_origin = $conv::option(opt(&mut p).map($conv::text));
                    let web_origin_id = $conv::option(opt_i64(&mut p));
                    let person_id = $conv::option(opt(&mut p).map($conv::text));
                    let sign_in = flag(&mut p);
                    let seen_tunnel = $conv::option(tunnel!(&mut p));
                    let device_tunnel = $conv::option(tunnel!(&mut p));
                    let d = rec::PickIn { admission, web_credential, web_origin, web_origin_id, person_id, sign_in, seen_tunnel, device_tunnel };
                    run!(n, $api::device_pick(black_box(&d)), |v| format!("{}{}{}{}{}{};{}",
                        u8::from(v.admission), u8::from(v.web_credential), u8::from(v.web_origin), u8::from(v.web_origin_id),
                        u8::from(v.person_id), u8::from(v.sign_in),
                        match v.tunnel { None => "-", Some($api::Tunnel::Tailscale) => "T", Some($api::Tunnel::Cloudflare) => "C" }))
                }
                "v1_spent" => {
                    let now: i64 = word(&mut p).parse().unwrap();
                    let kept = $conv::vec(rows(&mut p, |p| rec::Spent { id: $conv::text(s(p)), until: $conv::text(s(p)) }));
                    let ids = rows(&mut p, s);
                    run!(n, $api::v1_spent(black_box(&kept), black_box(&ids), black_box(now)), |v|
                        format!("{};{};{}", indices($conv::slice(&v.kept)), indices($conv::slice(&v.moved)), hex(&$conv::output(v.until))))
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
