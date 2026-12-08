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
fn optint(p: &mut Words) -> Option<i64> {
    let token = word(p);
    if token == "-" { None } else { Some(token.parse().unwrap()) }
}

mod native {
    pub fn text(s: String) -> String { s }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
    pub fn opt_usize(o: Option<usize>) -> Option<usize> { o }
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
    pub fn opt_usize(o: PruvOption<usize>) -> Option<usize> { match o { PruvOption::None => None, PruvOption::Some(v) => Some(v) } }
}
#[cfg(not(llvm))]
use native as abi;

// rs/llvm element enums are #[repr(i64)] without Copy: read the discriminant in place
macro_rules! disc_native { ($x:expr) => { $x as usize }; }
#[cfg(llvm)]
macro_rules! disc_abi { ($x:expr) => { unsafe { *(&$x as *const _ as *const i64) as usize } }; }
#[cfg(not(llvm))]
macro_rules! disc_abi { ($x:expr) => { $x as usize }; }

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

// The three calling shapes of the by-value entries: hand borrows, the rs/rust back end takes owned Option<record>, rs/llvm borrows the element.
macro_rules! call_rows_hand {
    ($api:ident, $term:expr, $checks:expr, $seen:expr, $last:expr, $lp:expr, $lr:expr, $apr:expr, $end:expr, $dels:expr, $comps:expr, $plans:expr, $budget:expr, $bd:expr, $queue:expr, $waits:expr) => {
        $api::attention_rows($term.as_ref(), $checks, $seen, $last.as_deref(), $lp, $lr, $apr.as_ref(), $end.as_ref(), $dels, $comps, $plans, $budget.as_deref(), $bd, $queue, $waits)
    };
}
macro_rules! call_rows_sol {
    ($api:ident, $term:expr, $checks:expr, $seen:expr, $last:expr, $lp:expr, $lr:expr, $apr:expr, $end:expr, $dels:expr, $comps:expr, $plans:expr, $budget:expr, $bd:expr, $queue:expr, $waits:expr) => {
        $api::attention_rows($term.clone(), $checks, $seen, $last, $lp, $lr, $apr.clone(), $end.clone(), $dels, $comps, $plans, $budget, $bd, $queue, $waits)
    };
}
macro_rules! call_app_hand { ($api:ident, $a:expr) => {{ let t = $api::approval_detail($a); (t.0 as usize, t.1 as usize) }}; }
macro_rules! call_app_rust { ($api:ident, $a:expr) => {{ let t = $api::approval_detail($a.clone()); (t.detail as usize, t.i18n as usize) }}; }
macro_rules! call_app_llvm { ($api:ident, $a:expr) => {{ let t = $api::approval_detail($a); (disc_abi!(t.detail), disc_abi!(t.i18n)) }}; }
macro_rules! call_failed_hand { ($api:ident, $c:expr, $l:expr) => { $api::failed_restart($c, $l.as_deref()) }; }
macro_rules! call_failed_sol { ($api:ident, $c:expr, $l:expr) => { $api::failed_restart($c, $l) }; }
macro_rules! call_held_hand { ($api:ident, $q:expr, $b:expr) => { $api::held_pick($q, $b.as_deref()) }; }
macro_rules! call_held_sol { ($api:ident, $q:expr, $b:expr) => { $api::held_pick($q, $b) }; }
macro_rules! call_notice_hand { ($api:ident, $k:expr, $p:expr, $b:expr) => { $api::notice_keys($k, $p, $b.as_deref()) }; }
macro_rules! call_notice_sol { ($api:ident, $k:expr, $p:expr, $b:expr) => { $api::notice_keys($k, $p, $b) }; }

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident, $disc:ident, $call_rows:ident, $call_app:ident, $call_failed:ident, $call_held:ident, $call_notice:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            macro_rules! akind {
                ($x:expr, $ns:ident) => { match $x {
                    0 => $ns::AKind::Result, 1 => $ns::AKind::Plan, 2 => $ns::AKind::Failed, 3 => $ns::AKind::Unknown, 4 => $ns::AKind::Held,
                    5 => $ns::AKind::Approval, 6 => $ns::AKind::Question, 7 => $ns::AKind::Delegation, 8 => $ns::AKind::Checks,
                    9 => $ns::AKind::Budget, 10 => $ns::AKind::BrowserWait, 11 => $ns::AKind::Schedule, _ => $ns::AKind::Sync,
                } };
            }
            macro_rules! stamp {
                ($p:expr) => { match word($p) { "a" => $api::Stamp::Absent, "b" => $api::Stamp::Bad, w => $api::Stamp::At(w.parse().unwrap()) } };
            }
            macro_rules! aprkind {
                ($x:expr, $ns:ident) => { match $x {
                    0 => $ns::AprKind::Command, 1 => $ns::AprKind::FileChange, 2 => $ns::AprKind::BrowserOrigin, 3 => $ns::AprKind::BrowserHandoff,
                    4 => $ns::AprKind::BrowserAction, 5 => $ns::AprKind::AppAction, 6 => $ns::AprKind::McpTool, 7 => $ns::AprKind::Elicitation,
                    _ => $ns::AprKind::Question,
                } };
            }
            macro_rules! approv {
                ($p:expr, $ns:ident) => {{
                    let kind = aprkind!(num($p), $ns);
                    $ns::Approv { kind, whole: flag($p), line: flag($p), i18n: flag($p), name: flag($p), origin: flag($p), title: flag($p),
                        has_app: flag($p), plan: flag($p), human: flag($p), message: flag($p), question: flag($p) }
                }};
            }
            macro_rules! comps {
                ($p:expr) => { $conv::vec(rows($p, |p| rec::Comp {
                    summary: flag(p),
                    status: match num(p) { 0 => rec::CStat::Completed, 1 => rec::CStat::Failed, _ => rec::CStat::Other },
                    restart: match num(p) { 0 => rec::Restart::Off, 1 => rec::Restart::Manual, _ => rec::Restart::Auto },
                    after: $conv::text(s(p)), has_after: flag(p), created: $conv::option(optint(p)), completed: $conv::option(optint(p)),
                    completed_bad: flag(p), error_line: flag(p), error_i18n: flag(p),
                })) };
            }
            macro_rules! queue {
                ($p:expr) => { $conv::vec(rows($p, |p| rec::HeldRow {
                    held: flag(p), budget_id: $conv::text(s(p)), has_budget: flag(p), line: flag(p), delivery: flag(p), reason: flag(p),
                })) };
            }
            match word(&mut p) {
                "quiet" => {
                    let items = $conv::vec(rows(&mut p, |p| {
                        let kind = akind!(num(p), rec);
                        let session = $conv::text(s(p));
                        let turn_found = flag(p);
                        let origin = match num(p) { 0 => rec::Origin::Other, 1 => rec::Origin::Delivery, _ => rec::Origin::Schedule };
                        rec::QItem { kind, session, turn_found, origin, schedule_id: $conv::text(s(p)) }
                    }));
                    let sessions = $conv::vec(rows(&mut p, |p| rec::SchedSess { id: $conv::text(s(p)), schedule_id: $conv::text(s(p)), created_at: $conv::option(optint(p)) }));
                    run!(n, $api::quiet_auto_results(bb(&items), bb(&sessions)), |v| indices(v.as_slice()))
                }
                "notice" => {
                    let kind = akind!(num(&mut p), $api);
                    let plan = flag(&mut p);
                    let body = opt(&mut p);
                    run!(n, $call_notice!($api, kind, plan, bb(&body)), |v| match v {
                        None => "-".to_string(),
                        Some(k) => format!("T{},D{}", k.title as usize, k.detail as usize),
                    })
                }
                "clip" => {
                    let value = s(&mut p);
                    run!(n, $api::clip_arg(bb(&value)), |v: Option<String>| v.map(|t| hex(&t)).unwrap_or_else(|| "-".into()))
                }
                "ended" => {
                    let status = match num(&mut p) { 0 => $api::TStatus::Completed, 1 => $api::TStatus::Unknown, 2 => $api::TStatus::Interrupted, _ => $api::TStatus::Failed };
                    let app_exit = flag(&mut p);
                    let at = optint(&mut p);
                    let seen = stamp!(&mut p);
                    run!(n, $api::ended_kind(black_box(status), black_box(app_exit), black_box(at), black_box(seen)), |v| match v {
                        None => "-".to_string(), Some(k) => (k as usize).to_string(),
                    })
                }
                "whole" => {
                    let (command, reason) = (s(&mut p), s(&mut p));
                    run!(n, $api::approval_whole(bb(&command), bb(&reason)), |v| u8::from(v).to_string())
                }
                "adetail" => {
                    let a = approv!(&mut p, rec);
                    run!(n, $call_app!($api, bb(&a)), |v| format!("{},{}", v.0, v.1))
                }
                "failed" => {
                    let comps = comps!(&mut p);
                    let last = opt(&mut p);
                    run!(n, $call_failed!($api, bb(&comps), bb(&last)), |v| match $conv::opt_usize(v) { None => "-".to_string(), Some(i) => i.to_string() })
                }
                "held" => {
                    let queue = queue!(&mut p);
                    let budget = opt(&mut p);
                    run!(n, $call_held!($api, bb(&queue), bb(&budget)), |v| match $conv::opt_usize(v.first) {
                        None => "-,0".to_string(), Some(i) => format!("{},{}", i, v.count),
                    })
                }
                "rows" => {
                    let term = match word(&mut p) {
                        "-" => None,
                        _ => { let asking = flag(&mut p); Some($api::Term { asking, done: stamp!(&mut p) }) }
                    };
                    let checks = num(&mut p);
                    let seen = stamp!(&mut p);
                    let last = opt(&mut p);
                    let last_prompt = flag(&mut p);
                    let last_running = flag(&mut p);
                    let approval = match word(&mut p) { "-" => None, _ => Some(approv!(&mut p, $api)) };
                    let ended = match word(&mut p) {
                        "-" => None,
                        _ => {
                            let status = match num(&mut p) { 0 => $api::TStatus::Completed, 1 => $api::TStatus::Unknown, 2 => $api::TStatus::Interrupted, _ => $api::TStatus::Failed };
                            Some($api::Ended { status, app_exit: flag(&mut p), at: optint(&mut p), line: flag(&mut p), prompt: flag(&mut p),
                                attachment: flag(&mut p), delivery: flag(&mut p), error_i18n: flag(&mut p) })
                        }
                    };
                    let dels = $conv::vec(rows(&mut p, |p| rec::Del { pending: flag(p), task: flag(p), apply: num(p), done: word(p).parse().unwrap(), done_ok: flag(p) }));
                    let comps = comps!(&mut p);
                    let plans = $conv::vec(rows(&mut p, |p| rec::Plan { pending: flag(p), line: flag(p) }));
                    let budget = opt(&mut p);
                    let budget_deliverable = flag(&mut p);
                    let queue = queue!(&mut p);
                    let waits = $conv::vec(rows(&mut p, |p| rec::Wait { handoff: flag(p) }));
                    // approval records are the top-level ones in the rows call
                    run!(n, $call_rows!($api, bb(&term), checks, seen, bb(&last), last_prompt, last_running, bb(&approval), bb(&ended),
                        bb(&dels), bb(&comps), bb(&plans), bb(&budget), budget_deliverable, bb(&queue), bb(&waits)),
                        |v| v.as_slice().iter().map(|r| format!("{},{},{},{},{},{},{}", $disc!(r.kind), r.index, $disc!(r.request), $disc!(r.detail),
                            $disc!(r.i18n), r.count, u8::from(r.whole))).collect::<Vec<_>>().join(";"))
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, native, disc_native, call_rows_hand, call_app_hand, call_failed_hand, call_held_hand, call_notice_hand);
#[cfg(all(not(llvm)))]
lane!(sol_case, sol, crate::sol, abi, disc_abi, call_rows_sol, call_app_rust, call_failed_sol, call_held_sol, call_notice_sol);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi, disc_abi, call_rows_sol, call_app_llvm, call_failed_sol, call_held_sol, call_notice_sol);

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
