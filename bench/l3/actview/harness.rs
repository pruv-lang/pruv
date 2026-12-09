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
fn otext(f: &mut It) -> Option<String> { match take(f) { "-" => None, x => Some(decode(x)) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn num(f: &mut It) -> usize { take(f).parse().unwrap() }
fn wire(f: &mut It) -> Option<h::WireText> {
    match take(f) {
        "-" => None,
        "W" => {
            let key = text(f);
            let has_args = flag(f);
            let args = (0..num(f)).map(|_| {
                let name = text(f);
                let value = match take(f) { "S" => h::ArgVal::Str(text(f)), "N" => h::ArgVal::Num(text(f)), "O" => h::ArgVal::Other, x => panic!("bad arg {x}") };
                h::WireArg { name, value }
            }).collect();
            Some(h::WireText { key, has_args, args })
        }
        x => panic!("bad wire {x}"),
    }
}
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = num(f); (0..n).map(|_| one(f)).collect() }
fn sstatus(x: &str) -> h::SStatus {
    match x {
        "pending" => h::SStatus::Pending, "running" => h::SStatus::Running, "done" => h::SStatus::Done, "failed" => h::SStatus::Failed,
        "skipped" => h::SStatus::Skipped, "not-run" => h::SStatus::NotRun, _ => panic!("bad status {x}"),
    }
}
fn pstate(x: &str) -> h::PState {
    match x {
        "waiting" => h::PState::Waiting, "running" => h::PState::Running, "stopped" => h::PState::Stopped, "finished" => h::PState::Finished,
        "rejected" => h::PState::Rejected, _ => panic!("bad plan state {x}"),
    }
}
fn oflag(f: &mut It) -> Option<bool> { match take(f) { "-" => None, "1" => Some(true), "0" => Some(false), x => panic!("bad flag {x}") } }
fn step(f: &mut It) -> h::Step {
    let (action, title, target, irreversible, problem, problem_i18n) = (text(f), text(f), otext(f), oflag(f), otext(f), wire(f));
    let status = sstatus(take(f));
    let (result, result_i18n) = (otext(f), wire(f));
    let preview = list(f, text);
    h::Step { action, title, target, preview, irreversible, problem, problem_i18n, status, result, result_i18n }
}
fn plan(f: &mut It) -> Option<h::Plan> {
    match take(f) {
        "-" => None,
        "P" => {
            let (id, title, state, stop_requested, summary) = (text(f), text(f), pstate(take(f)), oflag(f), otext(f));
            Some(h::Plan { id, title, steps: list(f, step), state, stop_requested, summary })
        }
        x => panic!("bad plan {x}"),
    }
}
fn chain(f: &mut It) -> Option<h::Chain> {
    match take(f) {
        "-" => None,
        "H" => { let (count, limit, extend) = (num(f), num(f), num(f)); Some(h::Chain { count, limit, extend, path: list(f, text), next: otext(f) }) }
        x => panic!("bad chain {x}"),
    }
}
fn change(f: &mut It) -> Option<h::Change> {
    match take(f) {
        "-" => None,
        "C" => Some(h::Change { from: text(f), to: text(f), from_i18n_json: otext(f), to_i18n_json: otext(f) }),
        x => panic!("bad change {x}"),
    }
}
fn app_action(f: &mut It) -> h::AppAction {
    let (action, title) = (text(f), text(f));
    let targets = match take(f) { "-" => None, "G" => Some(list(f, text)), x => panic!("bad targets {x}") };
    let (change, undo, undo_i18n_json, irreversible, external) = (change(f), otext(f), otext(f), oflag(f), oflag(f));
    let (details, details_i18n_json, plan, chain) = (otext(f), otext(f), plan(f), chain(f));
    h::AppAction { action, title, targets, change, undo, undo_i18n_json, irreversible, external, details, details_i18n_json, plan, chain }
}

enum Case {
    Act(h::AppAction),
    Ans(h::Answered),
}

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        let case = match take(&mut f) {
            "a" => Case::Act(app_action(&mut f)),
            "b" => {
                let from = match take(&mut f) { "-" => None, "local" => Some(h::AFrom::Local), "device" => Some(h::AFrom::Device), x => panic!("bad from {x}") };
                Case::Ans(h::Answered { from, by: otext(&mut f), device: otext(&mut f) })
            }
            x => panic!("bad case {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// What `JSON.stringify(out)` is for the answered rows: `{}` or `{"answeredBy":<value>}`.
fn answered_text(v: Option<String>) -> String { match v { Some(s) => format!("{{\"answeredBy\":{s}}}"), None => "{}".to_string() } }

macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        fn line(s: &String) -> e::Line { e::Line { text: t(s) } }
        fn step(s: &h::Step) -> e::Step {
            e::Step { action: t(&s.action), title: t(&s.title), target: opt(&s.target, |v| t(v)), preview: list(&s.preview, |v| t(v)), irreversible: s.irreversible,
                problem: opt(&s.problem, |v| t(v)), problem_i18n: opt(&s.problem_i18n, wire),
                status: match s.status { h::SStatus::Pending => e::SStatus::Pending, h::SStatus::Running => e::SStatus::Running, h::SStatus::Done => e::SStatus::Done,
                    h::SStatus::Failed => e::SStatus::Failed, h::SStatus::Skipped => e::SStatus::Skipped, h::SStatus::NotRun => e::SStatus::NotRun },
                result: opt(&s.result, |v| t(v)), result_i18n: opt(&s.result_i18n, wire) }
        }
        fn plan(p: &h::Plan) -> e::Plan {
            e::Plan { id: t(&p.id), title: t(&p.title), steps: list(&p.steps, step),
                state: match p.state { h::PState::Waiting => e::PState::Waiting, h::PState::Running => e::PState::Running, h::PState::Stopped => e::PState::Stopped,
                    h::PState::Finished => e::PState::Finished, h::PState::Rejected => e::PState::Rejected },
                stop_requested: p.stop_requested, summary: opt(&p.summary, |v| t(v)) }
        }
        fn app_action(a: &h::AppAction) -> e::AppAction {
            e::AppAction { action: t(&a.action), title: t(&a.title), targets: opt(&a.targets, |v| e::Targets { items: list(v, line) }),
                change: opt(&a.change, |c| e::Change { from: t(&c.from), to: t(&c.to), from_i18n_json: opt(&c.from_i18n_json, |v| t(v)), to_i18n_json: opt(&c.to_i18n_json, |v| t(v)) }),
                undo: opt(&a.undo, |v| t(v)), undo_i18n_json: opt(&a.undo_i18n_json, |v| t(v)), irreversible: a.irreversible, external: a.external,
                details: opt(&a.details, |v| t(v)), details_i18n_json: opt(&a.details_i18n_json, |v| t(v)), plan: opt(&a.plan, plan),
                chain: opt(&a.chain, |c| e::Chain { count: c.count, limit: c.limit, extend: c.extend, path: list(&c.path, line), next: opt(&c.next, |v| t(v)) }) }
        }
        fn answered(a: &h::Answered) -> e::Answered {
            e::Answered { from: a.from.as_ref().map(|v| match v { h::AFrom::Local => e::AFrom::Local, h::AFrom::Device => e::AFrom::Device }),
                by: opt(&a.by, |v| t(v)), device: opt(&a.device, |v| t(v)) }
        }
        pub enum Rec { Act(e::AppAction), Ans(e::Answered) }
        pub fn rec(c: &Case) -> Rec {
            match c { Case::Act(a) => Rec::Act(app_action(a)), Case::Ans(a) => Rec::Ans(answered(a)) }
        }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Act(a) => sol::app_action_of(a).as_str().to_string(),
                Rec::Ans(a) => answered_text(sol::answered_by_of(a).map(|s| s.as_str().to_string())),
            }
        }
        // timed: the shaped text is dropped as returned (no copy).
        pub fn shape(r: &Rec) {
            match r {
                Rec::Act(a) => { black_box(sol::app_action_of(black_box(a))); }
                Rec::Ans(a) => { black_box(sol::answered_by_of(black_box(a))); }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String {
        match r.0 { Case::Act(a) => h::app_action_of(a), Case::Ans(a) => answered_text(h::answered_by_of(a)) }
    }
    pub fn shape(r: &Rec) {
        match r.0 {
            Case::Act(a) => { black_box(h::app_action_of(black_box(a))); }
            Case::Ans(a) => { black_box(h::answered_by_of(black_box(a))); }
        }
    }
}

mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke)
// app_action_of_S: a plain approval (targets, a change, details, no plan), 1e5 calls. _M: a plan with 30 steps (3 preview lines each, i18n, problems), a
// 3000-unit details and 20 targets, 2000 calls. _L: 40 steps (30 written) with 60 preview lines of 120 units each, a 4000-unit details, 1000 targets and a
// chain path of 200, 100 calls. answered_by_of_S: a device answer, 1e6 calls.
fn some(s: &str) -> Option<String> { Some(s.to_string()) }
fn clip(s: &str, n: usize) -> String { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } s[..n].to_string() }
fn act_case(kind: char) -> h::AppAction {
    let mut a = h::AppAction { action: "request.send".into(), title: "메시지 보내기".into(), targets: Some(vec!["대화 하나".into(), "/Users/me/x".into()]),
        change: Some(h::Change { from: "이전".into(), to: "다음".into(), from_i18n_json: None, to_i18n_json: None }), undo: some("되돌리기"), undo_i18n_json: None,
        irreversible: Some(false), external: Some(true), details: some("자세한 내용 \"요약\""), details_i18n_json: some("[{\"key\":\"x.y\"}]"), plan: None, chain: None };
    if kind == 'S' { return a; }
    let (steps, lines, line_len, tl, details) = if kind == 'L' { (40, 60, 120, 1000, 4000) } else { (30, 3, 60, 20, 3000) };
    let word = "미리보기 줄 \"quote\" /path/x ";
    let steps = (0..steps).map(|i| h::Step {
        action: if i % 7 == 0 { "request.worktree-merge".into() } else { "request.send".into() }, title: format!("단계 {i}"), target: some("대화"),
        preview: (0..lines).map(|_| clip(&word.repeat(line_len / word.len() + 1), line_len)).collect(), irreversible: Some(i % 2 == 0),
        problem: if i % 3 == 0 { some(&clip(&word.repeat(20), 400)) } else { None },
        problem_i18n: if i % 3 == 0 { Some(h::WireText { key: "plan.problem.x".into(), has_args: true, args: vec![h::WireArg { name: "n".into(), value: h::ArgVal::Num("3".into()) }] }) } else { None },
        status: h::SStatus::Done, result: some("끝남"), result_i18n: None }).collect();
    a.plan = Some(h::Plan { id: "p1".into(), title: "계획".into(), steps, state: h::PState::Running, stop_requested: Some(false), summary: some("요약") });
    a.targets = Some((0..tl).map(|i| format!("대화 {i}")).collect());
    a.details = some(&clip(&word.repeat(details / word.len() + 1), details));
    a.details_i18n_json = some("[{\"key\":\"d\"}]");
    a.chain = Some(h::Chain { count: 3, limit: 10, extend: 5, path: (0..if kind == 'L' { 200 } else { 4 }).map(|i| format!("단계 {i}")).collect(), next: some("다음 단계") });
    a
}
fn cell_case(name: &str) -> Case {
    match name {
        "app_action_of_S" => Case::Act(act_case('S')),
        "app_action_of_M" => Case::Act(act_case('M')),
        "app_action_of_L" => Case::Act(act_case('L')),
        "answered_by_of_S" => Case::Ans(h::Answered { from: Some(h::AFrom::Device), by: some("내 폰"), device: some("dev-0001") }),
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
