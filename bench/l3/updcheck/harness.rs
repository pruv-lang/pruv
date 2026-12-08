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
fn opt_hex(s: Option<String>) -> String { s.as_deref().map(hex).unwrap_or_else(|| "-".into()) }

mod native {
    pub fn text(s: String) -> String { s }
    pub fn text_of(s: &String) -> String { s.clone() }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
    pub fn output(s: String) -> String { s }
    pub fn index(s: &Option<usize>) -> Option<usize> { *s }
    pub fn index_out(s: Option<usize>) -> Option<usize> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement}};
    pub fn text(s: String) -> PruvOwned<u8> { PruvOwned::from_str(&s) }
    pub fn text_of(s: &PruvOwned<u8>) -> String { String::from_utf8(s.as_slice().to_vec()).unwrap() }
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
}
#[cfg(not(llvm))]
use native as abi;

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

fn rel(p: &mut Words) -> i64 { word(p).parse().unwrap() }

macro_rules! lane {
    ($name:ident, $api:ident, $rec:path, $conv:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $rec as rec;
            let mut p = line.split_whitespace();
            macro_rules! entries {
                ($p:expr) => { $conv::vec(rows($p, |p| rec::HEntry {
                    id: $conv::option(opt(p).map($conv::text)), at: $conv::text(s(p)), to_release: rel(p), to_build: $conv::text(s(p)),
                })) };
            }
            macro_rules! fails {
                ($p:expr) => { $conv::vec(rows($p, |p| rec::Failed { release: rel(p), build: $conv::text(s(p)) })) };
            }
            macro_rules! flagval {
                ($p:expr) => { match word($p) {
                    "A" => rec::FlagVal::Absent, "T" => rec::FlagVal::True,
                    raw => rec::FlagVal::Text($conv::text(unhex(&raw[1..]))),
                } };
            }
            macro_rules! flagout {
                ($v:expr) => { match $v {
                    rec::FlagOut::Absent => "A".to_string(), rec::FlagOut::Bad => "B".to_string(),
                    rec::FlagOut::Given(t) => format!("G{}", hex(&$conv::text_of(&t))),
                } };
            }
            match word(&mut p) {
                "plan" => {
                    let id = opt(&mut p);
                    let entries = entries!(&mut p);
                    let failed = fails!(&mut p);
                    let added = fails!(&mut p);
                    run!(n, $api::history_plan(black_box(&entries), black_box(&id), black_box(&failed), black_box(&added)),
                         |v| format!("{};{}", indices(v.keep.as_slice()), v.add_failed as u8))
                }
                "failed" => {
                    let release = rel(&mut p);
                    let build = opt(&mut p);
                    let failed = fails!(&mut p);
                    run!(n, $api::failed_release(black_box(&failed), black_box(release), black_box(&build)),
                         |v| show_index($conv::index_out(v)))
                }
                "supp" => {
                    let phase = match num(&mut p) {
                        0 => $api::Phase::Prepared, 1 => $api::Phase::Draining, 2 => $api::Phase::BackedUp, 3 => $api::Phase::Switched,
                        4 => $api::Phase::Restarting, 5 => $api::Phase::Healthy, 6 => $api::Phase::RolledBack, 7 => $api::Phase::Stuck,
                        _ => $api::Phase::Aborted,
                    };
                    let id = s(&mut p);
                    let release = rel(&mut p);
                    let build = s(&mut p);
                    let started = s(&mut p);
                    let entries = entries!(&mut p);
                    run!(n, $api::supplement(phase, black_box(&id), release, black_box(&build), black_box(&started), black_box(&entries)),
                         |v| match v { $api::Supplement::Skip => "S", $api::Supplement::Add => "A", $api::Supplement::AddFailed => "F" }.to_string())
                }
                "flag" => {
                    let which = num(&mut p);
                    let val = flagval!(&mut p);
                    run!(n, match which {
                        0 => $api::data_dir_flag(black_box(&val)),
                        1 => $api::feed_flag(black_box(&val)),
                        _ => $api::absolute_flag(black_box(&val)),
                    }, |v| flagout!(v))
                }
                "check" => {
                    let [a, b, c] = std::array::from_fn(|_| flag(&mut p));
                    run!(n, $api::check_message(black_box(a), black_box(b), black_box(c)),
                         |v| match v { $api::CheckMsg::Latest => "L", $api::CheckMsg::NoAsset => "N", $api::CheckMsg::Skipped => "S", $api::CheckMsg::Newer => "W" }.to_string())
                }
                "shq" => {
                    let text = s(&mut p);
                    run!(n, $api::shq(black_box(&text)), |v| hex(&$conv::output(v)))
                }
                "recover" => {
                    let dir = s(&mut p);
                    run!(n, $api::recover_text(black_box(&dir)), |v| hex(&$conv::output(v)))
                }
                "describe" => {
                    let count = num(&mut p);
                    let journal = match num(&mut p) { 0 => $api::JState::Absent, 1 => $api::JState::Open, _ => $api::JState::Settled };
                    run!(n, $api::describe_pick(black_box(count), black_box(journal)),
                         |v| format!("{};{}", show_index($conv::index_out(v.last)), v.unfinished as u8))
                }
                "source" => {
                    let [a, b, c] = std::array::from_fn(|_| flag(&mut p));
                    run!(n, $api::history_source(black_box(a), black_box(b), black_box(c)),
                         |v| match v { $api::HistSource::Read => "R", $api::HistSource::Fresh => "F" }.to_string())
                }
                "settle" => {
                    let result = match num(&mut p) {
                        0 => $api::Res::Healthy, 1 => $api::Res::Switched, 2 => $api::Res::RolledBack, 3 => $api::Res::Stuck, _ => $api::Res::Aborted,
                    };
                    run!(n, $api::settle_pick(black_box(result)), |v: rec::SettlePick| {
                        let phase = match v.phase {
                            rec::Phase::Prepared => "prepared", rec::Phase::Draining => "draining", rec::Phase::BackedUp => "backed-up",
                            rec::Phase::Switched => "switched", rec::Phase::Restarting => "restarting", rec::Phase::Healthy => "healthy",
                            rec::Phase::RolledBack => "rolled-back", rec::Phase::Stuck => "stuck", rec::Phase::Aborted => "aborted",
                        };
                        let prune = match v.prune { rec::Prune::Skip => "skip", rec::Prune::ToAndFrom => "to-from", rec::Prune::FromOnly => "from-only" };
                        format!("{phase},{prune}")
                    })
                }
                "stuck" => {
                    let backup = flag(&mut p);
                    let left = flag(&mut p);
                    let reason = s(&mut p);
                    run!(n, $api::stuck_pick(black_box(backup), black_box(left), black_box(&reason)), |v: rec::StuckPick| {
                        let b = match v.backup { rec::Backup::Recorded => "R", rec::Backup::Missing => "M" };
                        let sv = match v.service { rec::Service::Left => "L", rec::Service::Stopped => "S" };
                        format!("{b},{sv},{}", hex(&$conv::text_of(&v.failed_reason)))
                    })
                }
                "sub" => {
                    let sub = opt(&mut p);
                    run!(n, $api::subcommand(black_box(&sub)),
                         |v| match v { $api::Sub::Check => "C", $api::Sub::Apply => "A", $api::Sub::Recover => "R", $api::Sub::Usage => "U" }.to_string())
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
