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
fn indices(v: &[usize]) -> String { v.iter().map(usize::to_string).collect::<Vec<_>>().join(",") }

mod native {
    pub fn text(s: String) -> String { s }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
    pub fn string(s: &String) -> String { s.clone() }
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
    pub fn string(s: &PruvOwned<u8>) -> String { String::from_utf8(s.as_slice().to_vec()).unwrap() }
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
            let texts = |p: &mut Words| rows(p, s);
            macro_rules! status {
                ($m:path, $x:expr) => { match $x {
                    0 => <$m>::Running, 1 => <$m>::Completed, 2 => <$m>::Failed, 3 => <$m>::Timeout,
                    4 => <$m>::Stopped, 5 => <$m>::Interrupted, _ => <$m>::Unknown,
                } };
            }
            macro_rules! mode {
                ($m:path, $x:expr) => { match $x {
                    0 => <$m>::Research, 1 => <$m>::Generate, 2 => <$m>::Check, 3 => <$m>::Write, _ => <$m>::Command,
                } };
            }
            macro_rules! strings {
                ($p:expr) => { $conv::vec(rows($p, |p| $conv::text(s(p)))) };
            }
            macro_rules! indices_of {
                ($v:expr) => { indices($v.as_slice()) };
            }
            match word(&mut p) {
                "blockers" => {
                    let delegs = $conv::vec(rows(&mut p, |p| {
                        let id = $conv::text(s(p));
                        let direct = flag(p);
                        let st = num(p);
                        let md = num(p);
                        let write = match word(p) {
                            "-" => None,
                            w => Some(rec::WriteRec { outcome: &w[1..2] == "1", any_unknown: &w[2..3] == "1" }),
                        };
                        let process = match word(p) {
                            "-" => None, "a" => Some(rec::Proc::Alive), "g" => Some(rec::Proc::Gone), _ => Some(rec::Proc::Unchecked),
                        };
                        rec::Deleg {
                            id, direct, status: status!(rec::DStatus, st), mode: mode!(rec::DMode, md),
                            write: $conv::option(write), process: $conv::option(process), released: flag(p),
                            delivered_turn: $conv::option(opt(p).map($conv::text)), canceled: flag(p), corrected: flag(p),
                            correction_delivered: flag(p), restart_notice: flag(p), app_exit: flag(p), has_result: flag(p),
                        }
                    }));
                    let queue = $conv::vec(rows(&mut p, |p| rec::Queued {
                        state: match num(p) { 0 => rec::QState::Pending, 1 => rec::QState::Waiting, _ => rec::QState::Held },
                        stuck: flag(p), delivery: strings!(p),
                    }));
                    let steers = $conv::vec(rows(&mut p, |p| rec::SteerRow { delivered: flag(p), live: flag(p), delivery: strings!(p) }));
                    run!(n, $api::restart_blockers(black_box(&delegs), black_box(&queue), black_box(&steers)),
                         |v| format!("{};{};{};{}", indices_of!(v.running), indices_of!(v.waiting), indices_of!(v.notices), indices_of!(v.parked)))
                }
                "notices" => {
                    let rows_in = $conv::vec(rows(&mut p, |p| rec::NoticeRow { unknown: flag(p), partial: flag(p) }));
                    let parked = num(&mut p);
                    run!(n, $api::notice_lines(black_box(&rows_in), black_box(parked)), |v| v.as_slice().iter().map(|l| format!("{}{},{}",
                        match l.kind { rec::NoticeKind::Unknown => 'U', rec::NoticeKind::Interrupted => 'I', rec::NoticeKind::Parked => 'P' },
                        l.at, u8::from(l.partial))).collect::<Vec<_>>().join(";"))
                }
                "fresh" => {
                    let (notice_ids, parked_ids, known) = (texts(&mut p), texts(&mut p), texts(&mut p));
                    let next = s(&mut p);
                    run!(n, $api::fresh_notices(black_box(&notice_ids), black_box(&parked_ids), black_box(&known), black_box(&next)),
                         |v| format!("{};{}", indices_of!(v.notices), indices_of!(v.parked)))
                }
                "settle_ids" => {
                    let (noticed, current) = (texts(&mut p), texts(&mut p));
                    run!(n, $api::settle_ids(black_box(&noticed), black_box(&current)), |v| indices_of!(v))
                }
                "settle_queue" => {
                    let queue = $conv::vec(rows(&mut p, |p| rec::QIn { has_text: flag(p), attachments: num(p), delivery: strings!(p) }));
                    let ids = texts(&mut p);
                    run!(n, $api::settle_queue(black_box(&queue), black_box(&ids)), |v| v.as_slice().iter().map(|o| match o.act {
                        rec::QAct::Keep => "K".to_string(),
                        rec::QAct::Rest => format!("R{}", o.rest.as_slice().iter().map(|x| hex(&$conv::string(x))).collect::<Vec<_>>().join(",")),
                        rec::QAct::Strip => "S".to_string(),
                        rec::QAct::Drop => "D".to_string(),
                    }).collect::<Vec<_>>().join(";"))
                }
                "orphan" => {
                    let found = flag(&mut p);
                    let (st, md, after) = (num(&mut p), num(&mut p), num(&mut p));
                    let open = flag(&mut p);
                    let plan = $api::orphan_plan(found, status!($api::DStatus, st), mode!($api::DMode, md));
                    run!(n, $api::orphan_after(black_box(status!($api::DStatus, after)), black_box(open)), |v| {
                        match plan {
                            $api::OrphanPlan::Skip => "Skip,0,0".to_string(),
                            $api::OrphanPlan::Command => format!("Command,{},{}", u8::from(v.end_run), u8::from(v.notice)),
                            $api::OrphanPlan::Worker => format!("Worker,{},{}", u8::from(v.end_run), u8::from(v.notice)),
                        }
                    })
                }
                "stop" => {
                    let here = |x: usize| match x { 0 => $api::Here::Absent, 1 => $api::Here::Same, _ => $api::Here::Other };
                    let (run, approval) = (num(&mut p), num(&mut p));
                    run!(n, $api::stop_verdict(black_box(here(run)), black_box(here(approval))), |v| match v {
                        $api::Stop::Abort => "Abort", $api::Stop::TryRecover => "TryRecover",
                        $api::Stop::CancelApproval => "CancelApproval", $api::Stop::Gone => "Gone",
                    }.to_string())
                }
                "cancel_prep" => {
                    let (mark, cancelled) = (flag(&mut p), flag(&mut p));
                    run!(n, $api::cancel_preparing(black_box(mark), black_box(cancelled)), |v| u8::from(v).to_string())
                }
                "pending" => {
                    let bits = $conv::vec(rows(&mut p, flag));
                    run!(n, $api::pending_indices(black_box(&bits)), |v| indices_of!(v))
                }
                "merge" => {
                    let prompts = texts(&mut p);
                    let (attachments, pending) = (num(&mut p), num(&mut p));
                    let draft = s(&mut p);
                    run!(n, $api::merge_into_draft(black_box(&prompts), black_box(attachments), black_box(pending), black_box(&draft)),
                         |v: Option<String>| v.map(|t| hex(&t)).unwrap_or_else(|| "-".into()))
                }
                "withdraw" => {
                    let (prompt, draft) = (s(&mut p), s(&mut p));
                    let (pending, attachments) = (num(&mut p), num(&mut p));
                    run!(n, $api::withdraw_fits(black_box(&prompt), black_box(&draft), black_box(pending), black_box(attachments)),
                         |v| u8::from(v).to_string())
                }
                "relocs" => {
                    let relocs = $conv::vec(rows(&mut p, |p| rec::Reloc { delivered_turn: $conv::option(opt(p).map($conv::text)) }));
                    let turn = s(&mut p);
                    run!(n, $api::relocations_to_clear(black_box(&relocs), black_box(&turn)), |v| indices_of!(v))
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
