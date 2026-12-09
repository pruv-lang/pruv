#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(ptr: *mut u8, old: usize, new: usize) {
    if !ptr.is_null() {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(old, Relaxed);
        let previous = LIVE.fetch_add(new, Relaxed);
        PEAK.fetch_max(previous + new, Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        allocated(ptr, layout.size(), size);
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

// ---------------------------------------------------------------- packet (neutral, lane independent)
fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(s: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * s.len());
    out.push('x');
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// The packet is read into the hand record types (the neutral host model); the Pruv lanes convert them outside the timed loop.
use hand as h;
type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn text(f: &mut It) -> String { decode(take(f)) }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn num(f: &mut It) -> usize { take(f).parse().unwrap() }
fn onum(f: &mut It) -> Option<usize> { match take(f) { "-" => None, x => Some(x.parse().unwrap()) } }
fn lang(x: &str) -> h::Lang { match x { "ko" => h::Lang::Ko, "en" => h::Lang::En, _ => panic!("bad language {x}") } }
fn stop(x: &str) -> Option<h::Stop> {
    match x { "-" => None, "user" => Some(h::Stop::User), "failure" => Some(h::Stop::Failure), "aborted" => Some(h::Stop::Aborted), _ => panic!("bad stop {x}") }
}
fn sstatus(x: &str) -> h::SStatus {
    match x {
        "pending" => h::SStatus::Pending, "running" => h::SStatus::Running, "done" => h::SStatus::Done, "failed" => h::SStatus::Failed,
        "skipped" => h::SStatus::Skipped, "not-run" => h::SStatus::NotRun, _ => panic!("bad status {x}"),
    }
}
fn outcome(x: &str) -> Option<h::Outcome> {
    match x {
        "-" => None, "done" => Some(h::Outcome::Done), "accepted" => Some(h::Outcome::Accepted), "blocked" => Some(h::Outcome::Blocked),
        "conflict" => Some(h::Outcome::Conflict), "partial" => Some(h::Outcome::Partial), "failed" => Some(h::Outcome::Failed),
        "unknown" => Some(h::Outcome::Unknown), _ => panic!("bad outcome {x}"),
    }
}
fn effect(x: &str) -> h::Effect { match x { "read" => h::Effect::Read, "view" => h::Effect::View, "change" => h::Effect::Change, _ => panic!("bad effect {x}") } }

enum Case {
    Fin(Vec<h::EndStep>, h::PlanEnd),
    Sum(h::Counts, h::Lang),
    Small(String, bool, usize, bool),
}

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        let case = match take(&mut f) {
            "f" => {
                let n = num(&mut f);
                let steps = (0..n).map(|_| {
                    let (status, oc) = (sstatus(take(&mut f)), outcome(take(&mut f)));
                    let (title_ko, title_en, title) = (text(&mut f), text(&mut f), text(&mut f));
                    h::EndStep { status, outcome: oc, title_ko, title_en, title, effect: effect(take(&mut f)) }
                }).collect();
                let stop = stop(take(&mut f));
                let failed_at = onum(&mut f);
                let given_title = flag(&mut f);
                let plan_title = text(&mut f);
                let language = lang(take(&mut f));
                let text_language = lang(take(&mut f));
                Case::Fin(steps, h::PlanEnd { stop, failed_at, given_title, plan_title, language, text_language })
            }
            "s" => {
                let (total, done, skipped, accepted) = (num(&mut f), num(&mut f), num(&mut f), num(&mut f));
                let stop = stop(take(&mut f));
                let failed_step = onum(&mut f);
                Case::Sum(h::Counts { total, done, skipped, accepted, stop, failed_step }, lang(take(&mut f)))
            }
            "m" => { let action = text(&mut f); Case::Small(action, flag(&mut f), num(&mut f), flag(&mut f)) }
            x => panic!("bad case {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn l(v: &h::Lang) -> e::Lang { match v { h::Lang::Ko => e::Lang::Ko, h::Lang::En => e::Lang::En } }
        fn st(v: &Option<h::Stop>) -> Option<e::Stop> {
            v.as_ref().map(|s| match s { h::Stop::User => e::Stop::User, h::Stop::Failure => e::Stop::Failure, h::Stop::Aborted => e::Stop::Aborted })
        }
        fn step(s: &h::EndStep) -> e::EndStep {
            e::EndStep {
                status: match s.status { h::SStatus::Pending => e::SStatus::Pending, h::SStatus::Running => e::SStatus::Running, h::SStatus::Done => e::SStatus::Done,
                    h::SStatus::Failed => e::SStatus::Failed, h::SStatus::Skipped => e::SStatus::Skipped, h::SStatus::NotRun => e::SStatus::NotRun },
                outcome: s.outcome.as_ref().map(|o| match o { h::Outcome::Done => e::Outcome::Done, h::Outcome::Accepted => e::Outcome::Accepted, h::Outcome::Blocked => e::Outcome::Blocked,
                    h::Outcome::Conflict => e::Outcome::Conflict, h::Outcome::Partial => e::Outcome::Partial, h::Outcome::Failed => e::Outcome::Failed, h::Outcome::Unknown => e::Outcome::Unknown }),
                title_ko: s.title_ko.clone(), title_en: s.title_en.clone(), title: s.title.clone(),
                effect: match s.effect { h::Effect::Read => e::Effect::Read, h::Effect::View => e::Effect::View, h::Effect::Change => e::Effect::Change },
            }
        }
        pub enum Rec { Fin(Vec<e::EndStep>, e::PlanEnd), Sum(e::Counts, e::Lang), Small(String, bool, usize, bool) }
        pub fn rec(c: &Case) -> Rec {
            match c {
                Case::Fin(steps, p) => Rec::Fin(steps.iter().map(step).collect(), e::PlanEnd { stop: st(&p.stop), failed_at: p.failed_at, given_title: p.given_title,
                    plan_title: p.plan_title.clone(), language: l(&p.language), text_language: l(&p.text_language) }),
                Case::Sum(c, said) => Rec::Sum(e::Counts { total: c.total, done: c.done, skipped: c.skipped, accepted: c.accepted, stop: st(&c.stop), failed_step: c.failed_step }, l(said)),
                Case::Small(a, f, t, r) => Rec::Small(a.clone(), *f, *t, *r),
            }
        }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Fin(steps, p) => sol::plan_finish(steps, p).as_str().to_string(),
                Rec::Sum(c, said) => sol::summary_in(*c, *said).as_str().to_string(),
                Rec::Small(a, f, t, r) => sol::small_summary(a, *f, *t, *r).to_string(),
            }
        }
        // timed: the shaped text is dropped as returned (no copy).
        pub fn shape(r: &Rec) {
            match r {
                Rec::Fin(steps, p) => { black_box(sol::plan_finish(black_box(steps), black_box(p))); }
                Rec::Sum(c, said) => { black_box(sol::summary_in(black_box(*c), black_box(*said))); }
                Rec::Small(a, f, t, r) => { black_box(sol::small_summary(black_box(a), *f, *t, *r)); }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String {
        match r.0 {
            Case::Fin(steps, p) => h::plan_finish(steps, p),
            Case::Sum(c, said) => h::summary_in(c, said),
            Case::Small(a, f, t, r) => h::small_summary(a, *f, *t, *r).to_string(),
        }
    }
    pub fn shape(r: &Rec) {
        match r.0 {
            Case::Fin(steps, p) => { black_box(h::plan_finish(black_box(steps), black_box(p))); }
            Case::Sum(c, said) => { black_box(h::summary_in(black_box(c), black_box(said))); }
            Case::Small(a, f, t, r) => { black_box(h::small_summary(black_box(a), *f, *t, *r)); }
        }
    }
}

mod ad_sol {
    use super::*;
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke)
// plan_finish_S: 3 steps all done, short titles, same language, 1e6 calls. _M: 30 steps with mixed statuses, a failure at step 17, 4 accepted, ko engine / en text,
// 60-unit titles, 1e5 calls. _L: 30 steps all done with 150-unit Korean titles (the detail clip), 1e4 calls. summary_in_S: 1e6 calls. small_summary_S: 1e7 calls.
fn mk(status: h::SStatus, oc: Option<h::Outcome>, len: usize, i: usize) -> h::EndStep {
    let ko: String = "단계이름".chars().cycle().take(len).collect();
    h::EndStep { status, outcome: oc, title_ko: format!("{i}{ko}"), title_en: format!("step {i} {}", "x".repeat(len)), title: format!("{ko}{i}"), effect: if i % 4 == 0 { h::Effect::Change } else { h::Effect::Read } }
}
fn cell_case(name: &str) -> Case {
    let end = |stop: Option<h::Stop>, failed_at: Option<usize>, lang: h::Lang, text_lang: h::Lang| h::PlanEnd { stop, failed_at, given_title: false, plan_title: "앱 동작 계획".to_string(), language: lang, text_language: text_lang };
    match name {
        "plan_finish_S" => Case::Fin((0..3).map(|i| mk(h::SStatus::Done, Some(h::Outcome::Done), 6, i)).collect(), end(None, None, h::Lang::Ko, h::Lang::Ko)),
        "plan_finish_M" => Case::Fin((0..30).map(|i| {
            if i < 16 { mk(h::SStatus::Done, if i % 4 == 0 { Some(h::Outcome::Accepted) } else { Some(h::Outcome::Done) }, 60, i) }
            else if i == 16 { mk(h::SStatus::Failed, Some(h::Outcome::Failed), 60, i) }
            else { mk(if i % 3 == 0 { h::SStatus::Pending } else { h::SStatus::Skipped }, None, 60, i) }
        }).collect(), end(Some(h::Stop::Failure), Some(16), h::Lang::Ko, h::Lang::En)),
        "plan_finish_L" => Case::Fin((0..30).map(|i| mk(h::SStatus::Done, Some(h::Outcome::Done), 150, i)).collect(), end(None, None, h::Lang::Ko, h::Lang::Ko)),
        "summary_in_S" => Case::Sum(h::Counts { total: 5, done: 5, skipped: 1, accepted: 2, stop: None, failed_step: None }, h::Lang::Ko),
        "small_summary_S" => Case::Small("request.create-session".to_string(), true, 4, true),
        other => panic!("unknown cell {other}"),
    }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = cell_case(name);
            let r = $a::rec(&case);
            bench(lane, name, rounds, calls, || $a::shape(&r));
        }
    }};
}

fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut()) {
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..calls { run(); }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    times.sort_unstable();
    println!(r#"{{"lane":"{lane}","cell":"{cell_name}","median_ns":{},"allocs_per_round":{},"peak_heap_bytes":{peak}}}"#,
             times[rounds / 2], allocs as f64 / rounds as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            let packet = std::fs::read_to_string(&args[2]).unwrap();
            for line in packet.lines() {
                let case = Case::read(line);
                println!("{}|{}", hex(&ad_hand::exec(&ad_hand::rec(&case))), hex(&ad_sol::exec(&ad_sol::rec(&case))));
            }
        }
        Some("perf") => {
            let cell_name = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            if selected.is_none() || selected == Some("hand") { (perf_cells!(ad_hand))(cell_name, "hand", rounds, calls); }
            if selected.is_none() || selected == Some("pruv") { (perf_cells!(ad_sol))(cell_name, "pruv", rounds, calls); }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}
