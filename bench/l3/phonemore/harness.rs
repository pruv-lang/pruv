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

// The packet is read into the hand record types (the neutral host model); the Pruv lane converts them outside the timed loop.
use hand as h;
type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn text(f: &mut It) -> String { decode(take(f)) }
fn otext(f: &mut It) -> Option<String> { match take(f) { "-" => None, x => Some(decode(x)) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn num(f: &mut It) -> usize { take(f).parse().unwrap() }
fn onum(f: &mut It) -> Option<usize> { match take(f) { "-" => None, x => Some(x.parse().unwrap()) } }
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = num(f); (0..n).map(|_| one(f)).collect() }
fn astate(x: &str) -> h::AState {
    match x {
        "starting" => h::AState::Starting, "running" => h::AState::Running, "completed" => h::AState::Completed, "failed" => h::AState::Failed,
        "interrupted" => h::AState::Interrupted, "closed" => h::AState::Closed, "unconfirmed" => h::AState::Unconfirmed, _ => panic!("bad agent state {x}"),
    }
}
fn missing(x: &str) -> Option<h::Missing> {
    match x {
        "-" => None, "not-found" => Some(h::Missing::NotFound), "temporary" => Some(h::Missing::Temporary), "self" => Some(h::Missing::SelfRef),
        "over-limit" => Some(h::Missing::OverLimit), "no-room" => Some(h::Missing::NoRoom), _ => panic!("bad missing {x}"),
    }
}
fn counter(x: &str) -> h::Counter {
    match x {
        "time" => h::Counter::Time, "delegations" => h::Counter::Delegations, "commands" => h::Counter::Commands, "reviews" => h::Counter::Reviews,
        "checks" => h::Counter::Checks, _ => panic!("bad counter {x}"),
    }
}
fn agent(f: &mut It) -> h::Agent {
    let (id, state, started_at) = (text(f), astate(take(f)), text(f));
    let (parent_thread_id, call_id, path, task) = (otext(f), otext(f), otext(f), otext(f));
    let (requested_model, requested_effort, model, configured_model, configured_effort, error, completed_at) = (otext(f), otext(f), otext(f), otext(f), otext(f), otext(f), otext(f));
    let has_result = match take(f) { "-" => None, "1" => Some(true), "0" => Some(false), x => panic!("bad hasResult {x}") };
    let (result_present, result_truncated) = (flag(f), flag(f));
    h::Agent { id, state, started_at, parent_thread_id, call_id, path, task, requested_model, requested_effort, model, configured_model, configured_effort, error, completed_at,
        has_result, result_present, result_truncated }
}
fn chat_ref(f: &mut It) -> h::ChatRef {
    let (id, title, read_at, excerpt, chars, trimmed) = (text(f), text(f), text(f), otext(f), onum(f), flag(f));
    h::ChatRef { id, title, read_at, excerpt, chars, trimmed, missing: missing(take(f)) }
}
fn budget(f: &mut It) -> (h::Budget, i64) {
    let (id, opened_at) = (text(f), text(f));
    let state = match take(f) { "open" => h::BState::Open, "halted" => h::BState::Halted, "closed" => h::BState::Closed, x => panic!("bad budget state {x}") };
    let limits = h::Limits { time_minutes: num(f), delegations: num(f), commands: num(f), reviews: num(f), checks: num(f) };
    let used = h::Used { active_ms: num(f), delegations: num(f), commands: num(f), reviews: num(f), checks: num(f), tools: num(f), failures: num(f), retries: num(f) };
    let unlimited = flag(f);
    let active_since = otext(f);
    let halt = match take(f) { "-" => None, "H" => Some(h::Halt { reason: counter(take(f)), at: text(f) }), x => panic!("bad halt {x}") };
    let auto_continue = match take(f) { "-" => None, "A" => Some(h::Auto { count: num(f), stopped: flag(f) }), x => panic!("bad auto {x}") };
    let now: i64 = take(f).parse().unwrap();
    (h::Budget { id, opened_at, state, limits, used, unlimited, active_since, halt, auto_continue }, now)
}

enum Case {
    Agents(Vec<h::Agent>), Auto(h::Base, bool), Refs(Vec<h::ChatRef>), Sync(h::Sync, bool), Canceled(h::Canceled), Budget(h::Budget, i64),
    Respond(h::Respond, h::More), Wait(Option<String>, h::More, String),
}

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        let case = match take(&mut f) {
            "a" => Case::Agents(list(&mut f, agent)),
            "p" => {
                let base = h::Base { id: text(&mut f), kind: text(&mut f), cwd: text(&mut f), created_at: text(&mut f), summary: text(&mut f), command: otext(&mut f) };
                Case::Auto(base, flag(&mut f))
            }
            "c" => Case::Refs(list(&mut f, chat_ref)),
            "s" => {
                let sync = h::Sync { owner: text(&mut f), owner_name: text(&mut f), origin_project_path: otext(&mut f) };
                Case::Sync(sync, flag(&mut f))
            }
            "l" => Case::Canceled(h::Canceled { id: text(&mut f), at: text(&mut f), title: text(&mut f), files: num(&mut f), fresh_thread: flag(&mut f), steer: flag(&mut f) }),
            "b" => { let (b, now) = budget(&mut f); Case::Budget(b, now) }
            "r" => {
                let args = h::Respond { raise_to_full: flag(&mut f), scope: otext(&mut f), handoff_agent: flag(&mut f) };
                let elicitation = flag(&mut f);
                Case::Respond(args, h::More { elicitation, browser: flag(&mut f) })
            }
            "w" => {
                let wait = otext(&mut f);
                let browser = flag(&mut f);
                let elicitation = flag(&mut f);
                Case::Wait(wait, h::More { elicitation, browser }, text(&mut f))
            }
            x => panic!("bad op {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// The host picks the text of sendRequestId from the entry's choice (`has_wait` is `waitId` truthy).
fn pick(wait: &Option<String>, chose: bool, request: &str) -> String {
    match wait { Some(w) if chose => w.clone(), _ => request.to_string() }
}
fn has_wait(wait: &Option<String>) -> bool { wait.as_deref().map_or(false, |w| !w.is_empty()) }

// Record conversion from the host model into the Pruv lane's types.
mod ad_sol {
    use super::*;
    use super::sol as e;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn astate(x: h::AState) -> e::AState {
        match x {
            h::AState::Starting => e::AState::Starting, h::AState::Running => e::AState::Running, h::AState::Completed => e::AState::Completed,
            h::AState::Failed => e::AState::Failed, h::AState::Interrupted => e::AState::Interrupted, h::AState::Closed => e::AState::Closed,
            h::AState::Unconfirmed => e::AState::Unconfirmed,
        }
    }
    fn missing(x: h::Missing) -> e::Missing {
        match x {
            h::Missing::NotFound => e::Missing::NotFound, h::Missing::Temporary => e::Missing::Temporary, h::Missing::SelfRef => e::Missing::SelfRef,
            h::Missing::OverLimit => e::Missing::OverLimit, h::Missing::NoRoom => e::Missing::NoRoom,
        }
    }
    fn counter(x: h::Counter) -> e::Counter {
        match x {
            h::Counter::Time => e::Counter::Time, h::Counter::Delegations => e::Counter::Delegations, h::Counter::Commands => e::Counter::Commands,
            h::Counter::Reviews => e::Counter::Reviews, h::Counter::Checks => e::Counter::Checks,
        }
    }
    fn agent(a: &h::Agent) -> e::Agent {
        e::Agent {
            id: t(&a.id), state: astate(a.state), started_at: t(&a.started_at), parent_thread_id: opt(&a.parent_thread_id, |s| t(s)), call_id: opt(&a.call_id, |s| t(s)),
            path: opt(&a.path, |s| t(s)), task: opt(&a.task, |s| t(s)), requested_model: opt(&a.requested_model, |s| t(s)), requested_effort: opt(&a.requested_effort, |s| t(s)),
            model: opt(&a.model, |s| t(s)), configured_model: opt(&a.configured_model, |s| t(s)), configured_effort: opt(&a.configured_effort, |s| t(s)),
            error: opt(&a.error, |s| t(s)), completed_at: opt(&a.completed_at, |s| t(s)), has_result: a.has_result, result_present: a.result_present, result_truncated: a.result_truncated,
        }
    }
    fn chat_ref(r: &h::ChatRef) -> e::ChatRef {
        e::ChatRef { id: t(&r.id), title: t(&r.title), read_at: t(&r.read_at), excerpt: opt(&r.excerpt, |s| t(s)), chars: r.chars, trimmed: r.trimmed, missing: r.missing.map(missing) }
    }
    fn budget(b: &h::Budget) -> e::Budget {
        e::Budget {
            id: t(&b.id), opened_at: t(&b.opened_at),
            state: match b.state { h::BState::Open => e::BState::Open, h::BState::Halted => e::BState::Halted, h::BState::Closed => e::BState::Closed },
            limits: e::Limits { time_minutes: b.limits.time_minutes, delegations: b.limits.delegations, commands: b.limits.commands, reviews: b.limits.reviews, checks: b.limits.checks },
            used: e::Used { active_ms: b.used.active_ms, delegations: b.used.delegations, commands: b.used.commands, reviews: b.used.reviews, checks: b.used.checks,
                tools: b.used.tools, failures: b.used.failures, retries: b.used.retries },
            unlimited: b.unlimited, active_since: opt(&b.active_since, |s| t(s)),
            halt: opt(&b.halt, |x| e::Halt { reason: counter(x.reason), at: t(&x.at) }), auto_continue: opt(&b.auto_continue, |x| e::Auto { count: x.count, stopped: x.stopped }),
        }
    }
    fn more(m: &h::More) -> e::More { e::More { elicitation: m.elicitation, browser: m.browser } }
    pub enum Rec {
        Agents(Vec<e::Agent>), Auto(e::Base, bool), Refs(Vec<e::ChatRef>), Sync(e::Sync, bool), Canceled(e::Canceled), Budget(e::Budget, i64),
        Respond(e::Respond, e::More), Wait(Option<String>, e::More, String),
    }
    pub fn rec(c: &Case) -> Rec {
        match c {
            Case::Agents(a) => Rec::Agents(a.iter().map(agent).collect()),
            Case::Auto(b, r) => Rec::Auto(e::Base { id: t(&b.id), kind: t(&b.kind), cwd: t(&b.cwd), created_at: t(&b.created_at), summary: t(&b.summary), command: opt(&b.command, |s| t(s)) }, *r),
            Case::Refs(r) => Rec::Refs(r.iter().map(chat_ref).collect()),
            Case::Sync(s, f) => Rec::Sync(e::Sync { owner: t(&s.owner), owner_name: t(&s.owner_name), origin_project_path: opt(&s.origin_project_path, |x| t(x)) }, *f),
            Case::Canceled(c) => Rec::Canceled(e::Canceled { id: t(&c.id), at: t(&c.at), title: t(&c.title), files: c.files, fresh_thread: c.fresh_thread, steer: c.steer }),
            Case::Budget(b, now) => Rec::Budget(budget(b), *now),
            Case::Respond(a, m) => Rec::Respond(e::Respond { raise_to_full: a.raise_to_full, scope: opt(&a.scope, |s| t(s)), handoff_agent: a.handoff_agent }, more(m)),
            Case::Wait(w, m, r) => Rec::Wait(w.clone(), more(m), r.clone()),
        }
    }
    // `None` is a closed budget (undefined in Lair).
    pub fn exec(r: &Rec) -> Option<String> {
        match r {
            Rec::Agents(a) => Some(sol::native_agents_of(a).as_str().to_string()),
            Rec::Auto(b, rowless) => Some(sol::auto_approval_of(b, *rowless).as_str().to_string()),
            Rec::Refs(x) => Some(sol::chat_refs_of(x).as_str().to_string()),
            Rec::Sync(s, f) => Some(sol::sync_view_of(s, *f).as_str().to_string()),
            Rec::Canceled(c) => Some(sol::last_canceled_of(c).as_str().to_string()),
            Rec::Budget(b, now) => sol::budget_view_of(b, *now).map(|s| s.as_str().to_string()),
            Rec::Respond(a, m) => Some(sol::respond_fields(a, m).as_str().to_string()),
            Rec::Wait(w, m, req) => Some(pick(w, sol::use_wait_id(has_wait(w), m), req)),
        }
    }
    // timed: the shaped text is dropped as returned (no copy).
    pub fn shape(r: &Rec) {
        match r {
            Rec::Agents(a) => { black_box(sol::native_agents_of(black_box(a))); }
            Rec::Refs(x) => { black_box(sol::chat_refs_of(black_box(x))); }
            Rec::Budget(b, now) => { black_box(sol::budget_view_of(black_box(b), *now)); }
            _ => panic!("no perf cell"),
        }
    }
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> Option<String> {
        match r.0 {
            Case::Agents(a) => Some(h::native_agents_of(a)),
            Case::Auto(b, rowless) => Some(h::auto_approval_of(b, *rowless)),
            Case::Refs(x) => Some(h::chat_refs_of(x)),
            Case::Sync(s, f) => Some(h::sync_view_of(s, *f)),
            Case::Canceled(c) => Some(h::last_canceled_of(c)),
            Case::Budget(b, now) => h::budget_view_of(b, *now),
            Case::Respond(a, m) => Some(h::respond_fields(a, m)),
            Case::Wait(w, m, req) => Some(pick(w, h::use_wait_id(has_wait(w), m), req)),
        }
    }
    pub fn shape(r: &Rec) {
        match r.0 {
            Case::Agents(a) => { black_box(h::native_agents_of(black_box(a))); }
            Case::Refs(x) => { black_box(h::chat_refs_of(black_box(x))); }
            Case::Budget(b, now) => { black_box(h::budget_view_of(black_box(b), *now)); }
            _ => panic!("no perf cell"),
        }
    }
}

// ---------------------------------------------------------------- perf cells (smoke)
// agents-S: 1 agent with the required fields only, 1e6 calls. agents-M: 20 agents with every field, 1e5 calls. budget-S: an open budget (active since, halt, auto
// continue, failures), 1e6 calls. refs-M: 50 chat refs with every field, 1e5 calls.
fn some(s: &str) -> Option<String> { Some(s.to_string()) }
fn small_agent() -> h::Agent {
    h::Agent { id: "agent-0001".into(), state: h::AState::Running, started_at: "2026-12-10T00:00:00.000Z".into(), parent_thread_id: None, call_id: None, path: None, task: None,
        requested_model: None, requested_effort: None, model: None, configured_model: None, configured_effort: None, error: None, completed_at: None,
        has_result: None, result_present: false, result_truncated: false }
}
fn full_agent(i: usize) -> h::Agent {
    h::Agent { id: format!("agent-{i:04}"), state: h::AState::Completed, started_at: "2026-12-10T00:00:00.000Z".into(), parent_thread_id: some("thread-parent-0001"),
        call_id: some("call-0001"), path: some("/root/worker/한글 경로"), task: some("조사: \"quoted\" 지시문 한 줄\n둘째 줄 with tab\t"),
        requested_model: some("gpt-6"), requested_effort: some("high"), model: some("gpt-6.2-astra"), configured_model: some("gpt-6"), configured_effort: some("xhigh"),
        error: some("none"), completed_at: some("2026-12-10T01:00:00.000Z"), has_result: Some(true), result_present: true, result_truncated: i % 3 == 0 }
}
fn cell_case(name: &str) -> Case {
    match name {
        "agents-S" => Case::Agents(vec![small_agent()]),
        "agents-M" => Case::Agents((0..20).map(full_agent).collect()),
        "budget-S" => Case::Budget(h::Budget { id: "budget-0001".into(), opened_at: "2026-12-10T00:00:00.000Z".into(), state: h::BState::Open,
            limits: h::Limits { time_minutes: 120, delegations: 24, commands: 3, reviews: 2, checks: 1 },
            used: h::Used { active_ms: 3_600_000, delegations: 4, commands: 1, reviews: 0, checks: 0, tools: 31, failures: 2, retries: 1 }, unlimited: false,
            active_since: some("2026-12-10T10:00:00.000Z"), halt: None, auto_continue: Some(h::Auto { count: 1, stopped: false }) }, 1_781_103_600_000),
        "refs-M" => Case::Refs((0..50).map(|i| h::ChatRef { id: format!("chat-{i:04}"), title: format!("참조한 대화 {i}"), read_at: "2026-12-10T00:00:00.000Z".into(),
            excerpt: some("앞부분 발췌 \"quoted\"\n둘째 줄"), chars: Some(1200 + i), trimmed: i % 2 == 0, missing: if i % 7 == 0 { Some(h::Missing::NotFound) } else { None } }).collect()),
        other => panic!("unknown cell {other}"),
    }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = cell_case(name);
            let rec = $a::rec(&case);
            bench(lane, name, rounds, calls, || { $a::shape(&rec); });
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


fn answer(x: Option<String>) -> String { match x { Some(s) => hex(&s), None => "-".to_string() } }

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            let packet = std::fs::read_to_string(&args[2]).unwrap();
            for line in packet.lines() {
                let case = Case::read(line);
                println!("{}|{}", answer(ad_hand::exec(&ad_hand::rec(&case))), answer(ad_sol::exec(&ad_sol::rec(&case))));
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
