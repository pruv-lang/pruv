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

fn bb<T: ?Sized>(x: &T) -> &T { black_box(x) }

fn measure<T>(n: usize, mut f: impl FnMut() -> T) -> (T, u128, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..n { black_box(f()); }
    let answer = black_box(f());
    (answer, start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline)
}

// Packet words (test harness only): `x`+hex strings, `-` for None, numeric enum codes.
type Words<'a> = std::str::SplitWhitespace<'a>;
fn word<'a>(p: &mut Words<'a>) -> &'a str { p.next().unwrap() }
fn num(p: &mut Words) -> usize { word(p).parse().unwrap() }
fn int(p: &mut Words) -> i64 { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn opt(p: &mut Words) -> Option<String> { word(p).strip_prefix('x').map(unhex) }
fn optnum(p: &mut Words) -> Option<usize> { match word(p) { "-" => None, t => Some(t.parse().unwrap()) } }
fn rows<T>(p: &mut Words, mut read: impl FnMut(&mut Words) -> T) -> Vec<T> {
    (0..num(p)).map(|_| read(p)).collect()
}

mod native {
    pub fn text(s: String) -> String { s }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement, PruvText}};
    pub fn text(s: String) -> PruvText { PruvOwned::from_str(&s) }
    pub fn option<T>(s: Option<T>) -> PruvOption<T> {
        match s { None => PruvOption::None, Some(v) => PruvOption::Some(v) }
    }
    pub fn vec<T: PruvElement>(s: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(s.len());
        for row in s { out.push(row); }
        out
    }
}
#[cfg(not(llvm))]
use native as abi;

// rs/llvm element enums are #[repr(i64)] without Copy: read the discriminant in place
macro_rules! disc_native { ($x:expr) => { $x as usize }; }
#[cfg(llvm)]
macro_rules! disc_abi { ($x:expr) => { unsafe { *(&$x as *const _ as *const i64) as usize } }; }
#[cfg(not(llvm))]
macro_rules! disc_abi { ($x:expr) => { $x as usize }; }
macro_rules! optd_native { ($x:expr) => { match &$x { None => "-".to_string(), Some(v) => (*v as usize).to_string() } }; }
macro_rules! optu_native { ($x:expr) => { match &$x { None => "-".to_string(), Some(v) => v.to_string() } }; }
#[cfg(llvm)]
macro_rules! optd_abi { ($x:expr) => { match &$x {
    crate::sol::pruv_elements::PruvOption::None => "-".to_string(),
    crate::sol::pruv_elements::PruvOption::Some(v) => disc_abi!(*v).to_string() } }; }
#[cfg(llvm)]
macro_rules! optu_abi { ($x:expr) => { match &$x {
    crate::sol::pruv_elements::PruvOption::None => "-".to_string(),
    crate::sol::pruv_elements::PruvOption::Some(v) => v.to_string() } }; }
#[cfg(not(llvm))]
macro_rules! optd_abi { ($x:expr) => { optd_native!($x) }; }
#[cfg(not(llvm))]
macro_rules! optu_abi { ($x:expr) => { optu_native!($x) }; }

macro_rules! strs_native { ($x:expr) => { $x.iter().map(|s| s.as_str()).collect::<Vec<&str>>() }; }
macro_rules! txt_native { ($x:expr) => { $x.as_str() }; }
#[cfg(llvm)]
macro_rules! strs_abi { ($x:expr) => { $x.as_slice().iter().map(|s| std::str::from_utf8(s.as_slice()).unwrap()).collect::<Vec<&str>>() }; }
#[cfg(llvm)]
macro_rules! txt_abi { ($x:expr) => { std::str::from_utf8($x.as_slice()).unwrap() }; }
#[cfg(not(llvm))]
macro_rules! strs_abi { ($x:expr) => { strs_native!($x) }; }
#[cfg(not(llvm))]
macro_rules! txt_abi { ($x:expr) => { txt_native!($x) }; }

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident, $disc:ident, $optd:ident, $optu:ident, $strs:ident, $txt:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            macro_rules! ast { ($x:expr) => { match $x { 0 => rec::AStatus::Preparing, 1 => rec::AStatus::Running, 2 => rec::AStatus::Completed,
                3 => rec::AStatus::Failed, 4 => rec::AStatus::Timeout, 5 => rec::AStatus::Stopped, 6 => rec::AStatus::Interrupted, _ => rec::AStatus::Unknown } }; }
            macro_rules! att { ($p:expr) => {{
                let status = ast!(num($p));
                let blocked = flag($p);
                let reap_failed = flag($p);
                let files_error = flag($p);
                let has_place = flag($p);
                let has_error = flag($p);
                rec::Att { status, blocked, reap_failed, files_error, has_place, has_error, files: $conv::option(optnum($p)) }
            }}; }
            macro_rules! outc { ($p:expr) => { match word($p) { "-" => None, "0" => Some($api::Outcome::Applied), _ => Some($api::Outcome::Discarded) } }; }
            match word(&mut p) {
                "worker" => {
                    let scope = s(&mut p);
                    let start = s(&mut p);
                    run!(n, $api::worker_tail(bb(&scope), bb(&start)), |v| $txt!(v).to_string())
                }
                "apply" => {
                    let running = flag(&mut p);
                    let outcome = outc!(&mut p);
                    let ops = num(&mut p);
                    let pick = num(&mut p);
                    let attempts = $conv::vec(rows(&mut p, |p| att!(p)));
                    run!(n, $api::apply_problem(running, outcome, ops, bb(&attempts), pick), |v| optd_native!(v))
                }
                "wpick" => {
                    let write_mode = flag(&mut p);
                    let has_write = flag(&mut p);
                    let outcome = outc!(&mut p);
                    let scheduled = flag(&mut p);
                    let attempts = $conv::vec(rows(&mut p, |p| att!(p)));
                    run!(n, $api::write_waiting_pick(write_mode, has_write, outcome, scheduled, bb(&attempts)), |v| u8::from(v).to_string())
                }
                "wapply" => {
                    let write_mode = flag(&mut p);
                    let has_write = flag(&mut p);
                    let running = flag(&mut p);
                    let outcome = outc!(&mut p);
                    let scheduled = flag(&mut p);
                    let attempts = $conv::vec(rows(&mut p, |p| att!(p)));
                    run!(n, $api::write_apply_waiting(write_mode, has_write, running, outcome, scheduled, bb(&attempts)), |v| v.to_string())
                }
                "live" => {
                    let attempts = $conv::vec(rows(&mut p, |p| att!(p)));
                    run!(n, $api::live_attempts(bb(&attempts)), |v| v.to_string())
                }
                "aggr" => {
                    let map_interrupted = flag(&mut p);
                    let attempts = $conv::vec(rows(&mut p, |p| att!(p)));
                    run!(n, $api::aggregate_status(bb(&attempts), map_interrupted), |v| (v as usize).to_string())
                }
                "clip" => {
                    let units = num(&mut p);
                    let text = s(&mut p);
                    run!(n, $api::clip_text(bb(&text), units), |v| format!("{},{}", v.end, u8::from(v.over)))
                }
                "settle" => {
                    let unconfirmed = flag(&mut p);
                    let error = $conv::option(opt(&mut p).map(|x| $conv::text(x)));
                    let files = $conv::option(optnum(&mut p));
                    let blocked = flag(&mut p);
                    let ignored_new = flag(&mut p);
                    let reap_failed = flag(&mut p);
                    let has_place = flag(&mut p);
                    let got = rec::Got { unconfirmed, error, files, blocked, ignored_new };
                    run!(n, $api::settle_attempt(bb(&got), reap_failed, has_place), |v| format!("{},{},{},{},{}", u8::from(v.clear_pid), u8::from(v.result_unknown),
                        match &v.error { None => "-".to_string(), Some(e) => format!("e{}", e.len()) }, u8::from(v.keep_ignored), u8::from(v.remove_place)))
                }
                "pick" => {
                    let policy_on = flag(&mut p);
                    let recovered = flag(&mut p);
                    let attempts = $conv::vec(rows(&mut p, |p| att!(p)));
                    run!(n, $api::settle_pick(bb(&attempts), policy_on, recovered), |v| format!("{},{},{},{}", $optu!(v.auto), v.candidates, $disc!(v.mode), $optu!(v.first_error)))
                }
                "cut" => {
                    let count = num(&mut p);
                    run!(n, $api::cut_paths(count), |v| format!("{},{}", v.kept, v.rest))
                }
                "sweep" => {
                    let delegs = $conv::vec(rows(&mut p, |p| {
                        let id = $conv::text(s(p));
                        let root = $conv::text(s(p));
                        let attempts = $conv::vec(rows(p, |p| {
                            let placed = $conv::text(s(p));
                            let status = ast!(num(p));
                            let place_dir = $conv::option(opt(p).map(|x| $conv::text(x)));
                            let place_removed = flag(p);
                            let worker_started = flag(p);
                            let start_cp = flag(p);
                            rec::AttP { placed, status, place_dir, place_removed, worker_started, start_cp }
                        }));
                        rec::DelegW { id, root, attempts }
                    }));
                    let dropped: Vec<String> = rows(&mut p, |p| s(p));
                    run!(n, $api::sweep_sets(bb(&delegs), bb(&dropped)), |v| {
                        let one = |x: Vec<&str>| format!("{}:{}", x.len(), x.join("|"));
                        [one($strs!(v.live)), one($strs!(v.roots)), one($strs!(v.known)), one($strs!(v.released))].join(";")
                    })
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, native, disc_native, optd_native, optu_native, strs_native, txt_native);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, abi, disc_abi, optd_abi, optu_abi, strs_native, txt_native);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi, disc_abi, optd_abi, optu_abi, strs_abi, txt_abi);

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
