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
fn ouint(f: &mut It) -> Option<usize> { match take(f) { "-" => None, x => Some(x.parse().unwrap()) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn count(f: &mut It) -> usize { take(f).parse().unwrap() }
fn wire(f: &mut It) -> Option<h::WireText> {
    match take(f) {
        "-" => None,
        "W" => {
            let key = text(f);
            let has_args = flag(f);
            let args = (0..count(f)).map(|_| {
                let name = text(f);
                let value = match take(f) { "S" => h::ArgVal::Str(text(f)), "N" => h::ArgVal::Num(text(f)), "O" => h::ArgVal::Other, x => panic!("bad arg {x}") };
                h::WireArg { name, value }
            }).collect();
            Some(h::WireText { key, has_args, args })
        }
        x => panic!("bad wire {x}"),
    }
}
fn akind(x: &str) -> h::AKind {
    match x {
        "approval" => h::AKind::Approval, "question" => h::AKind::Question, "failed" => h::AKind::Failed, "unknown" => h::AKind::Unknown, "held" => h::AKind::Held,
        "result" => h::AKind::Result, "delegation" => h::AKind::Delegation, "plan" => h::AKind::Plan, "checks" => h::AKind::Checks, "schedule" => h::AKind::Schedule,
        "sync" => h::AKind::Sync, "budget" => h::AKind::Budget, "browser-wait" => h::AKind::BrowserWait, _ => panic!("bad kind {x}"),
    }
}
fn apkind(x: &str) -> h::ApKind {
    match x {
        "command" => h::ApKind::Command, "file-change" => h::ApKind::FileChange, "question" => h::ApKind::Question, "elicitation" => h::ApKind::Elicitation,
        "browser-origin" => h::ApKind::BrowserOrigin, "browser-handoff" => h::ApKind::BrowserHandoff, "browser-action" => h::ApKind::BrowserAction,
        "mcp-tool" => h::ApKind::McpTool, "app-action" => h::ApKind::AppAction, _ => panic!("bad approval kind {x}"),
    }
}
fn item(f: &mut It) -> h::Item {
    let (key, kind) = (text(f), akind(take(f)));
    let (session_id, session_title, turn_id, queue_item_id, request, request_i18n) = (text(f), text(f), otext(f), otext(f), otext(f), wire(f));
    let (detail, detail_i18n, at, item_count) = (text(f), wire(f), text(f), ouint(f));
    let approval = match take(f) {
        "-" => None,
        "P" => Some(h::Ap { id: text(f), attempt_id: text(f), kind: apkind(take(f)), command: otext(f), cwd: text(f), reason: otext(f), origin: otext(f) }),
        x => panic!("bad approval {x}"),
    };
    let (approval_id, delegation_id) = (otext(f), otext(f));
    let checks = match take(f) {
        "-" => None,
        "C" => Some(h::Checks { number: count(f), outcome: match take(f) { "pass" => h::COutcome::Pass, "fail" => h::COutcome::Fail, x => panic!("bad outcome {x}") } }),
        x => panic!("bad checks {x}"),
    };
    h::Item { key, kind, session_id, session_title, turn_id, queue_item_id, request, request_i18n, detail, detail_i18n, at, count: item_count, approval, approval_id, delegation_id, checks }
}

enum Case { Of { item: h::Item, structured: bool, browser: bool }, Differs { items: Vec<h::Item> } }

impl Case {
    fn read(line: &str) -> Case {
        let mut f = line.split_ascii_whitespace();
        let case = match take(&mut f) {
            "a" => { let (structured, browser) = (flag(&mut f), flag(&mut f)); Case::Of { item: item(&mut f), structured, browser } }
            "d" => { let n = count(&mut f); Case::Differs { items: (0..n).map(|_| item(&mut f)).collect() } }
            x => panic!("bad kind {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// Record conversion from the host model; `t`, `opt` and `list` are the lane's text, option and list builders.
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        pub fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        pub fn item(x: &h::Item) -> e::Item {
            e::Item {
                key: t(&x.key),
                kind: match x.kind {
                    h::AKind::Approval => e::AKind::Approval, h::AKind::Question => e::AKind::Question, h::AKind::Failed => e::AKind::Failed, h::AKind::Unknown => e::AKind::Unknown,
                    h::AKind::Held => e::AKind::Held, h::AKind::Result => e::AKind::Result, h::AKind::Delegation => e::AKind::Delegation, h::AKind::Plan => e::AKind::Plan,
                    h::AKind::Checks => e::AKind::Checks, h::AKind::Schedule => e::AKind::Schedule, h::AKind::Sync => e::AKind::Sync, h::AKind::Budget => e::AKind::Budget,
                    h::AKind::BrowserWait => e::AKind::BrowserWait },
                session_id: t(&x.session_id), session_title: t(&x.session_title), turn_id: opt(&x.turn_id, |s| t(s)), queue_item_id: opt(&x.queue_item_id, |s| t(s)),
                request: opt(&x.request, |s| t(s)), request_i18n: opt(&x.request_i18n, wire), detail: t(&x.detail), detail_i18n: opt(&x.detail_i18n, wire), at: t(&x.at),
                count: x.count,
                approval: opt(&x.approval, |a| e::Ap { id: t(&a.id), attempt_id: t(&a.attempt_id), kind: match a.kind {
                        h::ApKind::Command => e::ApKind::Command, h::ApKind::FileChange => e::ApKind::FileChange, h::ApKind::Question => e::ApKind::Question,
                        h::ApKind::Elicitation => e::ApKind::Elicitation, h::ApKind::BrowserOrigin => e::ApKind::BrowserOrigin, h::ApKind::BrowserHandoff => e::ApKind::BrowserHandoff,
                        h::ApKind::BrowserAction => e::ApKind::BrowserAction, h::ApKind::McpTool => e::ApKind::McpTool, h::ApKind::AppAction => e::ApKind::AppAction },
                    command: opt(&a.command, |s| t(s)), cwd: t(&a.cwd), reason: opt(&a.reason, |s| t(s)), origin: opt(&a.origin, |s| t(s)) }),
                approval_id: opt(&x.approval_id, |s| t(s)), delegation_id: opt(&x.delegation_id, |s| t(s)),
                checks: opt(&x.checks, |c| e::Checks { number: c.number, outcome: match c.outcome { h::COutcome::Pass => e::COutcome::Pass, h::COutcome::Fail => e::COutcome::Fail } }),
            }
        }
        pub enum Rec { Of { item: e::Item, structured: bool, browser: bool }, Differs { items: Vec<e::Item> } }
        pub fn rec(c: &Case) -> Rec {
            match c {
                Case::Of { item: x, structured, browser } => Rec::Of { item: item(x), structured: *structured, browser: *browser },
                Case::Differs { items } => Rec::Differs { items: list(items, item) },
            }
        }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Of { item, structured, browser } => sol::attention_of(item, *structured, *browser).as_str().to_string(),
                Rec::Differs { items } => if sol::attention_differs(items) { "true".to_string() } else { "false".to_string() },
            }
        }
        // timed: the shaped text is dropped as returned (no copy); `flip` alternates the browser flag of an `Of` cell.
        pub fn shape(r: &Rec, flip: bool) {
            match r {
                Rec::Of { item, structured, browser } => { black_box(sol::attention_of(black_box(item), *structured, *browser ^ flip)); }
                Rec::Differs { items } => { black_box(sol::attention_differs(black_box(items))); }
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
            Case::Of { item, structured, browser } => h::attention_of(item, *structured, *browser),
            Case::Differs { items } => if h::attention_differs(items) { "true".to_string() } else { "false".to_string() },
        }
    }
    pub fn shape(r: &Rec, flip: bool) {
        match r.0 {
            Case::Of { item, structured, browser } => { black_box(h::attention_of(black_box(item), *structured, *browser ^ flip)); }
            Case::Differs { items } => { black_box(h::attention_differs(black_box(items))); }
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
// attention_of_S: a command approval item, 1e6 calls. attention_of_M: a browser-handoff item with a 4 KiB reason holding paths and i18n args
// to scrub, `browser` alternating false / true, 1e4 calls. attention_of_L: a 64 KiB multi-line detail with markdown prefixes, 100 calls.
// attention_differs_M: 1000 items, the app-action approval last, 1e4 calls.
fn cell_wire(key: &str) -> Option<h::WireText> {
    Some(h::WireText { key: key.into(), has_args: true, args: vec![
        h::WireArg { name: "path".into(), value: h::ArgVal::Str("/Users/me/proj/src/main.rs".into()) }, h::WireArg { name: "n".into(), value: h::ArgVal::Num("3".into()) }] })
}
fn cell_item(kind: h::AKind, ap: Option<h::Ap>) -> h::Item {
    let some = |s: &str| Some(s.to_string());
    h::Item { key: "approval:att-0042".into(), kind, session_id: "ses-0001".into(), session_title: "리팩터링 작업".into(), turn_id: some("turn-0042"), queue_item_id: None,
        request: some("테스트를 돌려 줘"), request_i18n: cell_wire("attention.request"), detail: "cargo test --release 를 실행해도 될까?".into(), detail_i18n: cell_wire("attention.detail"),
        at: "2026-12-10T03:04:05.000Z".into(), count: Some(3), approval: ap, approval_id: some("q-1"), delegation_id: some("del-0001"),
        checks: Some(h::Checks { number: 1234, outcome: h::COutcome::Pass }) }
}
fn cell_ap(kind: h::ApKind, reason: Option<String>) -> h::Ap {
    h::Ap { id: "ap-1".into(), attempt_id: "att-1".into(), kind, command: Some("cargo test --release".into()), cwd: "/Users/me/proj".into(), reason, origin: Some("claude".into()) }
}
fn clip(s: &str, n: usize) -> String { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } s[..n].to_string() }
fn cell_case(name: &str) -> Case {
    match name {
        "attention_of_S" => Case::Of { item: cell_item(h::AKind::Approval, Some(cell_ap(h::ApKind::Command, Some("테스트 실행".into())))), structured: true, browser: true },
        "attention_of_M" => {
            let reason = "페이지 로그인 필요 /Users/me/proj/notes/todo.md 열기 (재시도 3) 주소 https://example.com/a/b 확인 ".repeat(4096 / 60 + 1); let reason = clip(&reason, 4096);
            let mut item = cell_item(h::AKind::Approval, Some(cell_ap(h::ApKind::BrowserHandoff, Some(reason))));
            item.detail_i18n = Some(h::WireText { key: "attention.handoff".into(), has_args: true, args: vec![
                h::WireArg { name: "path".into(), value: h::ArgVal::Str("/Users/me/proj/src/main.rs".into()) }, h::WireArg { name: "reason".into(), value: h::ArgVal::Str("open (/a/b/c) 실패".into()) },
                h::WireArg { name: "n".into(), value: h::ArgVal::Num("3".into()) }] });
            Case::Of { item, structured: true, browser: false }
        }
        "attention_of_L" => {
            let mut item = cell_item(h::AKind::Failed, None);
            item.detail = "## 실패 로그\n- 줄 하나 **굵게** 읽기/쓰기 오류\n> 인용 줄 /tmp/x\n1. 번호 줄 끝\n".repeat(64 * 1024 / 40 + 1);
            item.detail = clip(&item.detail, 64 * 1024);
            Case::Of { item, structured: false, browser: false }
        }
        "attention_differs_M" => {
            let mut items: Vec<h::Item> = (0..999).map(|i| cell_item(if i % 3 == 0 { h::AKind::Approval } else { h::AKind::Result },
                if i % 3 == 0 { Some(cell_ap([h::ApKind::Command, h::ApKind::McpTool, h::ApKind::BrowserHandoff, h::ApKind::FileChange][i % 4], None)) } else { None })).collect();
            items.push(cell_item(h::AKind::Approval, Some(cell_ap(h::ApKind::AppAction, None))));
            Case::Differs { items }
        }
        other => panic!("unknown cell {other}"),
    }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = cell_case(name);
            let r = $a::rec(&case);
            let mut flip = false;
            bench(lane, name, rounds, calls, || { $a::shape(&r, flip && name == "attention_of_M"); flip = !flip; });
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
