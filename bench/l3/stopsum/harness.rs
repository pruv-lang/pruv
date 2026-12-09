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
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = num(f); (0..n).map(|_| one(f)).collect() }
fn otext(f: &mut It) -> Option<String> { match take(f) { "-" => None, x => Some(decode(x)) } }
fn queue(f: &mut It) -> Vec<h::QItem> { list(f, |f| h::QItem { id: text(f), state: text(f) }) }
fn turns(f: &mut It) -> Vec<h::Turn> {
    list(f, |f| h::Turn { id: text(f), status: text(f), steers: list(f, |f| h::Steer { id: text(f), status: text(f) }) })
}
fn recv(f: &mut It) -> h::Recv {
    match take(f) { "S" => h::Recv::Str(text(f)), "A" => h::Recv::Array(num(f)), "N" => h::Recv::Null, "K" => h::Recv::Kind(text(f)), x => panic!("bad recv {x}") }
}

#[derive(Clone, Copy)]
enum NameK { Send, Stop, Other }
enum Case {
    Summary { has_target: bool, queue: Vec<h::QItem>, turns: Vec<h::Turn>, name: NameK, session_id: Option<String>, request_id: Option<String>, fallback_id: String, was_running: bool },
    Had(Vec<h::Turn>),
    Explain { name: String, session_id: h::Recv, delegation_id: h::Recv, kind: u8, ok: bool, key: Option<String> },
    Leftover { merge: u8, dirty: usize, outcome: u8, entry_name: String, backup_dir: Option<String>, ko: bool },
}

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        let f = &mut f;
        let case = match take(f) {
            "s" => {
                let (has_target, queue, turns) = (flag(f), queue(f), turns(f));
                let name = match take(f) { "send" => NameK::Send, "stop" => NameK::Stop, "other" => NameK::Other, x => panic!("bad name {x}") };
                Case::Summary { has_target, queue, turns, name, session_id: otext(f), request_id: otext(f), fallback_id: text(f), was_running: flag(f) }
            }
            "h" => Case::Had(turns(f)),
            "e" => {
                let (name, session_id, delegation_id) = (text(f), recv(f), recv(f));
                let kind = match take(f) { "aborted" => 0, "timeout" => 1, "obj" => 2, x => panic!("bad kind {x}") };
                Case::Explain { name, session_id, delegation_id, kind, ok: flag(f), key: otext(f) }
            }
            "l" => {
                let merge = match take(f) { "merge" => 0, "sync" => 1, "other" => 2, x => panic!("bad merge {x}") };
                let dirty = num(f);
                let outcome = match take(f) { "partial" => 0, "conflict" => 1, "other" => 2, x => panic!("bad outcome {x}") };
                let entry_name = text(f);
                let backup_dir = otext(f);
                let ko = match take(f) { "ko" => true, "en" => false, x => panic!("bad lang {x}") };
                Case::Leftover { merge, dirty, outcome, entry_name, backup_dir, ko }
            }
            x => panic!("bad case {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

fn opt_text(o: Option<String>) -> String { match o { Some(s) => format!("S{s}"), None => "N".to_string() } }

// Record conversion from the host model; `t` and `list` are the lane's text and list builders.
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn queue(x: &[h::QItem]) -> Vec<e::QItem> { list(x, |q| e::QItem { id: t(&q.id), state: t(&q.state) }) }
        fn turns(x: &[h::Turn]) -> Vec<e::Turn> {
            list(x, |u| e::Turn { id: t(&u.id), status: t(&u.status), steers: list(&u.steers, |s| e::Steer { id: t(&s.id), status: t(&s.status) }) })
        }
        fn recv(r: &h::Recv) -> e::Recv {
            match r { h::Recv::Str(s) => e::Recv::Str(t(s)), h::Recv::Array(n) => e::Recv::Array(*n), h::Recv::Null => e::Recv::Null, h::Recv::Kind(s) => e::Recv::Kind(t(s)) }
        }
        pub enum Rec {
            Summary { has_target: bool, queue: Vec<e::QItem>, turns: Vec<e::Turn>, name: NameK, session_id: Option<String>, request_id: Option<String>, fallback_id: String, was_running: bool },
            Had(Vec<e::Turn>),
            Explain { name: String, session_id: e::Recv, delegation_id: e::Recv, kind: u8, ok: bool, key: Option<String> },
            Leftover { merge: u8, dirty: usize, outcome: u8, entry_name: String, backup_dir: Option<String>, ko: bool },
        }
        pub fn rec(c: &Case) -> Rec {
            match c {
                Case::Summary { has_target, queue: q, turns: u, name, session_id, request_id, fallback_id, was_running } => Rec::Summary { has_target: *has_target,
                    queue: queue(q), turns: turns(u), name: *name, session_id: session_id.as_ref().map(|s| t(s)), request_id: request_id.as_ref().map(|s| t(s)),
                    fallback_id: t(fallback_id), was_running: *was_running },
                Case::Had(u) => Rec::Had(turns(u)),
                Case::Explain { name, session_id, delegation_id, kind, ok, key } => Rec::Explain { name: t(name), session_id: recv(session_id), delegation_id: recv(delegation_id),
                    kind: *kind, ok: *ok, key: key.as_ref().map(|s| t(s)) },
                Case::Leftover { merge, dirty, outcome, entry_name, backup_dir, ko } => Rec::Leftover { merge: *merge, dirty: *dirty, outcome: *outcome, entry_name: t(entry_name),
                    backup_dir: backup_dir.as_ref().map(|s| t(s)), ko: *ko },
            }
        }
        fn name(n: NameK) -> e::Name { match n { NameK::Send => e::Name::Send, NameK::Stop => e::Name::Stop, NameK::Other => e::Name::Other } }
        fn rkind(k: u8) -> e::RKind { match k { 0 => e::RKind::Aborted, 1 => e::RKind::Timeout, _ => e::RKind::Obj } }
        fn merge(m: u8) -> e::MergeAction { match m { 0 => e::MergeAction::Merge, 1 => e::MergeAction::SyncBase, _ => e::MergeAction::Other } }
        fn outcome(o: u8) -> e::Outcome { match o { 0 => e::Outcome::Partial, 1 => e::Outcome::Conflict, _ => e::Outcome::Other } }
        fn lang(ko: bool) -> e::Lang { if ko { e::Lang::Ko } else { e::Lang::En } }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Summary { has_target, queue, turns, name: n, session_id, request_id, fallback_id, was_running } =>
                    sol::send_stop_summary(*has_target, queue, turns, name(*n), session_id, request_id, fallback_id, *was_running).as_str().to_string(),
                Rec::Had(u) => sol::had_running_turn(u).to_string(),
                Rec::Explain { name, session_id, delegation_id, kind, ok, key } => sol::explain_reply(name, session_id, delegation_id, rkind(*kind), *ok, key).as_str().to_string(),
                Rec::Leftover { merge: m, dirty, outcome: o, entry_name, backup_dir, ko } =>
                    opt_text(sol::leftover_line(merge(*m), *dirty, outcome(*o), entry_name, backup_dir, lang(*ko)).map(|s| s.as_str().to_string())),
            }
        }
        // timed: the shaped text is dropped as returned (no copy).
        pub fn shape(r: &Rec) {
            match r {
                Rec::Summary { has_target, queue, turns, name: n, session_id, request_id, fallback_id, was_running } => {
                    black_box(sol::send_stop_summary(*has_target, black_box(queue), black_box(turns), name(*n), session_id, request_id, fallback_id, *was_running));
                }
                Rec::Had(u) => { black_box(sol::had_running_turn(black_box(u))); }
                Rec::Explain { name, session_id, delegation_id, kind, ok, key } => { black_box(sol::explain_reply(black_box(name), session_id, delegation_id, rkind(*kind), *ok, key)); }
                Rec::Leftover { merge: m, dirty, outcome: o, entry_name, backup_dir, ko } => {
                    black_box(sol::leftover_line(merge(*m), *dirty, outcome(*o), entry_name, backup_dir, lang(*ko)));
                }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    fn name(n: NameK) -> h::Name { match n { NameK::Send => h::Name::Send, NameK::Stop => h::Name::Stop, NameK::Other => h::Name::Other } }
    fn rkind(k: u8) -> h::RKind { match k { 0 => h::RKind::Aborted, 1 => h::RKind::Timeout, _ => h::RKind::Obj } }
    fn merge(m: u8) -> h::MergeAction { match m { 0 => h::MergeAction::Merge, 1 => h::MergeAction::SyncBase, _ => h::MergeAction::Other } }
    fn outcome(o: u8) -> h::Outcome { match o { 0 => h::Outcome::Partial, 1 => h::Outcome::Conflict, _ => h::Outcome::Other } }
    fn lang(ko: bool) -> h::Lang { if ko { h::Lang::Ko } else { h::Lang::En } }
    pub fn exec(r: &Rec) -> String {
        match r.0 {
            Case::Summary { has_target, queue, turns, name: n, session_id, request_id, fallback_id, was_running } =>
                h::send_stop_summary(*has_target, queue, turns, &name(*n), session_id, request_id, fallback_id, *was_running),
            Case::Had(u) => h::had_running_turn(u).to_string(),
            Case::Explain { name, session_id, delegation_id, kind, ok, key } => h::explain_reply(name, session_id, delegation_id, &rkind(*kind), *ok, key),
            Case::Leftover { merge: m, dirty, outcome: o, entry_name, backup_dir, ko } =>
                opt_text(h::leftover_line(&merge(*m), *dirty, &outcome(*o), entry_name, backup_dir, &lang(*ko))),
        }
    }
    pub fn shape(r: &Rec) {
        match r.0 {
            Case::Summary { has_target, queue, turns, name: n, session_id, request_id, fallback_id, was_running } => {
                black_box(h::send_stop_summary(*has_target, black_box(queue), black_box(turns), &name(*n), session_id, request_id, fallback_id, *was_running));
            }
            Case::Had(u) => { black_box(h::had_running_turn(black_box(u))); }
            Case::Explain { name, session_id, delegation_id, kind, ok, key } => { black_box(h::explain_reply(black_box(name), session_id, delegation_id, &rkind(*kind), *ok, key)); }
            Case::Leftover { merge: m, dirty, outcome: o, entry_name, backup_dir, ko } => {
                black_box(h::leftover_line(&merge(*m), *dirty, &outcome(*o), entry_name, backup_dir, &lang(*ko)));
            }
        }
    }
}

mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke)
// send_stop_summary_S: a started request (1 turn, 3 queue items), 1e6 calls. _M: 2000 queue items (every third held), request id near the end, 1e4 calls.
// _L: 100000 queue items, 100 calls. explain_reply_S: a delegation-gone reply, 1e6 calls. leftover_line_S: a merge line, 1e6 calls.
fn item(i: usize) -> h::QItem { h::QItem { id: format!("q{i}"), state: ["pending", "held", "waiting"][i % 3].to_string() } }
fn summary_case(n: usize) -> Case {
    let turns = (0..3).map(|i| h::Turn { id: format!("t{i}"), status: "completed".into(), steers: vec![h::Steer { id: format!("s{i}"), status: "accepted".into() }] }).collect();
    Case::Summary { has_target: true, queue: (0..n).map(item).collect(), turns, name: NameK::Send, session_id: Some("sess-0001".to_string()),
        request_id: Some(format!("q{}", n.saturating_sub(1))), fallback_id: "fb".into(), was_running: false }
}
fn cell_case(name: &str) -> Case {
    match name {
        "send_stop_summary_S" => summary_case(3),
        "send_stop_summary_M" => summary_case(2000),
        "send_stop_summary_L" => summary_case(100_000),
        "explain_reply_S" => Case::Explain { name: "request.stop-delegation".into(), session_id: h::Recv::Str("0123456789abcdef0123456789abcdef0123".into()), delegation_id: h::Recv::Array(3),
            kind: 2, ok: false, key: Some("wireWork.stop.delegationGone".into()) },
        "leftover_line_S" => Case::Leftover { merge: 0, dirty: 2, outcome: 0, entry_name: "request.merge".into(), backup_dir: None, ko: true },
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
