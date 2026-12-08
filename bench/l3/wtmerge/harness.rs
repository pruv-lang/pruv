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

type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn option(field: &str) -> Option<String> { (field != "-").then(|| decode(field)) }
fn flag(field: &str) -> bool { match field { "1" => true, "0" => false, _ => panic!("bad flag {field}") } }
fn tri(field: &str) -> Option<bool> { match field { "-" => None, other => Some(flag(other)) } }
fn texts(f: &mut It) -> Vec<String> { let n: usize = take(f).parse().unwrap(); (0..n).map(|_| decode(take(f))).collect() }

#[derive(Clone)]
struct Row { source: String, result: String, squash: bool, at: String }
fn row(f: &mut It) -> Row { let source = decode(take(f)); let result = decode(take(f)); let squash = flag(take(f)); Row { source, result, squash, at: decode(take(f)) } }

enum Case {
    Gate { message: String, head_same: bool, unresolved: bool, dirty: usize, ancestor: bool },
    Finish { failed: bool, conflicts: usize, undone: bool, oid: Option<String>, head: String },
    Oid7 { oid: String },
    Merged { prev: Vec<Row>, add: Row },
    Planned { paths: Vec<String> },
    Recover { why: String, hint: String },
    Reconcile { kind: usize, stage: usize, dir: bool, reg: Option<bool>, link: bool, overlap: bool },
    Settle { has_step: bool, leftover: Option<bool>, same: Option<bool>, has_head: bool, landed: Option<bool> },
    Recheck { has_step: bool, leftover: bool, same: bool, has_head: bool, ancestor: bool, squash: bool },
}

impl Case {
    fn read(line: &str) -> Self {
        let mut fields = line.split_ascii_whitespace();
        let f = &mut fields;
        let kind = take(f);
        let case = match kind {
            "gate" => { let message = decode(take(f)); let head_same = flag(take(f)); let unresolved = flag(take(f)); let dirty = take(f).parse().unwrap();
                Self::Gate { message, head_same, unresolved, dirty, ancestor: flag(take(f)) } }
            "finish" => { let failed = flag(take(f)); let conflicts = take(f).parse().unwrap(); let undone = flag(take(f)); let oid = option(take(f));
                Self::Finish { failed, conflicts, undone, oid, head: decode(take(f)) } }
            "oid7" => Self::Oid7 { oid: decode(take(f)) },
            "merged" => { let n: usize = take(f).parse().unwrap(); let prev = (0..n).map(|_| row(f)).collect(); Self::Merged { prev, add: row(f) } }
            "planned" => Self::Planned { paths: texts(f) },
            "recover" => { let why = decode(take(f)); Self::Recover { why, hint: decode(take(f)) } }
            "reconcile" => { let kind = take(f).parse().unwrap(); let stage = take(f).parse().unwrap(); let dir = flag(take(f)); let reg = tri(take(f)); let link = flag(take(f));
                Self::Reconcile { kind, stage, dir, reg, link, overlap: flag(take(f)) } }
            "settle" => { let has_step = flag(take(f)); let leftover = tri(take(f)); let same = tri(take(f)); let has_head = flag(take(f));
                Self::Settle { has_step, leftover, same, has_head, landed: tri(take(f)) } }
            "recheck" => { let has_step = flag(take(f)); let leftover = flag(take(f)); let same = flag(take(f)); let has_head = flag(take(f)); let ancestor = flag(take(f));
                Self::Recheck { has_step, leftover, same, has_head, ancestor, squash: flag(take(f)) } }
            _ => panic!("unknown case kind {kind}"),
        };
        assert!(fields.next().is_none(), "surplus packet fields");
        case
    }
}

fn encode(value: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * value.len());
    out.push('x');
    for b in value.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn done<T>(render: bool, v: T, f: impl FnOnce(&T) -> String) -> String {
    if render { f(&v) } else { black_box(&v); String::new() }
}
fn mrow(source: &str, result: &str, squash: bool, at: &str) -> String { format!("m {} {} {} {}", encode(source), encode(result), squash as u8, encode(at)) }

const KINDS: [&str; 2] = ["worktree", "copy"];
const STAGES: [&str; 8] = ["creating", "ready", "preparing", "merging", "removed", "broken", "setup-failed", "recovery-needed"];

// ---------------------------------------------------------------- lane adapters (hand Rust and rs/rust share one body)
macro_rules! adapter_rs {
    ($ad:ident, $m:ident) => {
        mod $ad {
            use super::*;
            use super::$m as m;

            pub fn gate(message: &str, head_same: bool, unresolved: bool, dirty: usize, ancestor: bool, render: bool) -> String {
                let v = m::merge_gate(message, head_same, unresolved, dirty, ancestor);
                done(render, v, |v| match v { m::Gate::Go(t) => format!("go {}", encode(t)), m::Gate::Changed => "changed".into(), m::Gate::Unresolved => "unresolved".into(),
                    m::Gate::NoChange => "nochange".into(), m::Gate::MessageNeeded => "message".into() })
            }
            pub fn finish(failed: bool, conflicts: usize, undone: bool, oid: &Option<String>, head: &str, render: bool) -> String {
                let v = m::merge_finish(failed, conflicts, undone, oid, head);
                done(render, v, |v| match v { m::Finish::Recovery => "recovery".into(), m::Finish::Conflict(n) => format!("conflict {n}"), m::Finish::Failed => "failed".into(),
                    m::Finish::NoChange => "nochange".into(), m::Finish::Merged => "merged".into() })
            }
            pub fn oid7(oid: &str, render: bool) -> String { let v = m::oid7(oid); done(render, v, |v| encode(v)) }
            pub fn merged(prev: &Vec<Row>, add: &Row, render: bool) -> String {
                let p: Vec<m::Merged> = prev.iter().map(|r| m::Merged { source_oid: r.source.clone(), result_oid: r.result.clone(), squash: r.squash, at: r.at.clone() }).collect();
                let a = m::Merged { source_oid: add.source.clone(), result_oid: add.result.clone(), squash: add.squash, at: add.at.clone() };
                let v = m::merged_list(p, a);
                done(render, v, |v| v.iter().map(|r| mrow(&r.source_oid, &r.result_oid, r.squash, &r.at)).collect::<Vec<_>>().join("\n"))
            }
            pub fn planned(paths: &Vec<String>, render: bool) -> String {
                let v = m::step_planned(paths.clone());
                done(render, v, |v| match v { None => "none".into(), Some(p) => format!("some {}", p.iter().map(|x| encode(x)).collect::<Vec<_>>().join(" ")) })
            }
            pub fn recover(why: &str, hint: &str, render: bool) -> String { let v = m::recovery_text(why, hint); done(render, v, |v| encode(v)) }
            pub fn reconcile(kind: usize, stage: usize, dir: bool, reg: Option<bool>, link: bool, overlap: bool, render: bool) -> String {
                let k = [m::Kind::Worktree, m::Kind::Copy][kind];
                let s = [m::Stage::Creating, m::Stage::Ready, m::Stage::Preparing, m::Stage::Merging, m::Stage::Removed, m::Stage::Broken, m::Stage::SetupFailed, m::Stage::RecoveryNeeded][stage];
                let rec = m::Rec { kind: k, stage: s, dir_present: dir, registered: reg, link_lost: link, port_overlaps: overlap };
                let v = m::reconcile_step(&rec);
                done(render, v, |v| match v {
                    m::Next::Keep => "keep".into(), m::Next::Revive(d) => format!("revive {}", *d as u8), m::Next::Ready => "ready".into(),
                    m::Next::Broken(w) => format!("broken {}", match w { m::Why::CopyInterrupted => "copy-interrupted", m::Why::FolderMissing => "folder-missing",
                        m::Why::CreateUnverified => "create-unverified", m::Why::CreateNotMade => "create-not-made", m::Why::CreateInterrupted => "create-interrupted" }),
                    m::Next::SetupFailed => "setup-failed".into(), m::Next::Settle => "settle".into() })
            }
            pub fn settle(has_step: bool, leftover: Option<bool>, same: Option<bool>, has_head: bool, landed: Option<bool>, render: bool) -> String {
                let v = m::settle_step(has_step, leftover, same, has_head, landed);
                done(render, v, |v| match v { m::Settle::NoStep => "nostep", m::Settle::Leftover => "leftover", m::Settle::CheckFailed => "checkfailed",
                    m::Settle::Ready => "ready", m::Settle::Landed => "landed", m::Settle::Moved => "moved" }.to_string())
            }
            pub fn recheck(has_step: bool, leftover: bool, same: bool, has_head: bool, ancestor: bool, squash: bool, render: bool) -> String {
                let v = m::recheck_step(has_step, leftover, same, has_head, ancestor, squash);
                done(render, v, |v| match v { m::Recheck::NoRecord => "norecord", m::Recheck::Leftover => "leftover", m::Recheck::Before => "before",
                    m::Recheck::Landed => "landed", m::Recheck::SquashLanded => "squashlanded", m::Recheck::Moved => "moved" }.to_string())
            }
        }
    };
}

adapter_rs!(ad_hand, hand);
#[cfg(not(llvm))]
adapter_rs!(ad_sol, sol);

#[cfg(llvm)]
mod ad_ll {
    use super::*;
    use super::sol as m;
    use super::sol::pruv_elements as e;
    use super::sol::pruv_elements::PruvOption as O;
    use super::sol::pruv_owned::{PruvOwned, PruvText};

    fn txt(s: &PruvText) -> &str { std::str::from_utf8(s.as_slice()).unwrap() }
    fn s(x: &str) -> PruvText { PruvOwned::from_str(x) }
    fn ob(x: Option<bool>) -> O<bool> { match x { Some(b) => O::Some(b), None => O::None } }
    fn mk(r: &Row) -> e::Merged { e::Merged { source_oid: s(&r.source), result_oid: s(&r.result), squash: r.squash, at: s(&r.at) } }

    pub fn gate(message: &str, head_same: bool, unresolved: bool, dirty: usize, ancestor: bool, render: bool) -> String {
        let v = m::merge_gate(message, head_same, unresolved, dirty, ancestor);
        done(render, v, |v| match v { e::Gate::Go(t) => format!("go {}", encode(txt(t))), e::Gate::Changed => "changed".into(), e::Gate::Unresolved => "unresolved".into(),
            e::Gate::NoChange => "nochange".into(), e::Gate::MessageNeeded => "message".into() })
    }
    pub fn finish(failed: bool, conflicts: usize, undone: bool, oid: &Option<String>, head: &str, render: bool) -> String {
        let v = m::merge_finish(failed, conflicts, undone, oid, head);
        done(render, v, |v| match v { m::Finish::Recovery => "recovery".into(), m::Finish::Conflict(n) => format!("conflict {n}"), m::Finish::Failed => "failed".into(),
            m::Finish::NoChange => "nochange".into(), m::Finish::Merged => "merged".into() })
    }
    pub fn oid7(oid: &str, render: bool) -> String { let v = m::oid7(oid); done(render, v, |v| encode(txt(v))) }
    pub fn merged(prev: &Vec<Row>, add: &Row, render: bool) -> String {
        let mut p = PruvOwned::with_capacity(prev.len().max(1));
        for r in prev { p.push(mk(r)); }
        let v = m::merged_list(p, mk(add));
        done(render, v, |v| v.as_slice().iter().map(|r| mrow(txt(&r.source_oid), txt(&r.result_oid), r.squash, txt(&r.at))).collect::<Vec<_>>().join("\n"))
    }
    pub fn planned(paths: &Vec<String>, render: bool) -> String {
        let v = m::step_planned(paths.clone());
        done(render, v, |v| match v { None => "none".into(), Some(p) => format!("some {}", p.iter().map(|x| encode(x)).collect::<Vec<_>>().join(" ")) })
    }
    pub fn recover(why: &str, hint: &str, render: bool) -> String { let v = m::recovery_text(why, hint); done(render, v, |v| encode(txt(v))) }
    pub fn reconcile(kind: usize, stage: usize, dir: bool, reg: Option<bool>, link: bool, overlap: bool, render: bool) -> String {
        let k = [e::Kind::Worktree, e::Kind::Copy].into_iter().nth(kind).unwrap();
        let st = [e::Stage::Creating, e::Stage::Ready, e::Stage::Preparing, e::Stage::Merging, e::Stage::Removed, e::Stage::Broken, e::Stage::SetupFailed, e::Stage::RecoveryNeeded]
            .into_iter().nth(stage).unwrap();
        let rec = e::Rec { kind: k, stage: st, dir_present: dir, registered: ob(reg), link_lost: link, port_overlaps: overlap };
        let v = m::reconcile_step(&rec);
        done(render, v, |v| match v {
            m::Next::Keep => "keep".into(), m::Next::Revive(d) => format!("revive {}", *d as u8), m::Next::Ready => "ready".into(),
            m::Next::Broken(w) => format!("broken {}", match w { m::Why::CopyInterrupted => "copy-interrupted", m::Why::FolderMissing => "folder-missing",
                m::Why::CreateUnverified => "create-unverified", m::Why::CreateNotMade => "create-not-made", m::Why::CreateInterrupted => "create-interrupted" }),
            m::Next::SetupFailed => "setup-failed".into(), m::Next::Settle => "settle".into() })
    }
    pub fn settle(has_step: bool, leftover: Option<bool>, same: Option<bool>, has_head: bool, landed: Option<bool>, render: bool) -> String {
        let v = m::settle_step(has_step, leftover, same, has_head, landed);
        done(render, v, |v| match v { m::Settle::NoStep => "nostep", m::Settle::Leftover => "leftover", m::Settle::CheckFailed => "checkfailed",
            m::Settle::Ready => "ready", m::Settle::Landed => "landed", m::Settle::Moved => "moved" }.to_string())
    }
    pub fn recheck(has_step: bool, leftover: bool, same: bool, has_head: bool, ancestor: bool, squash: bool, render: bool) -> String {
        let v = m::recheck_step(has_step, leftover, same, has_head, ancestor, squash);
        done(render, v, |v| match v { m::Recheck::NoRecord => "norecord", m::Recheck::Leftover => "leftover", m::Recheck::Before => "before",
            m::Recheck::Landed => "landed", m::Recheck::SquashLanded => "squashlanded", m::Recheck::Moved => "moved" }.to_string())
    }
}

// ---------------------------------------------------------------- glue, one copy per lane
macro_rules! lane {
    ($lane:ident, $ad:ident) => {
        mod $lane {
            use super::*;
            use super::$ad as ad;

            pub fn exec(case: &Case, render: bool) -> String {
                match case {
                    Case::Gate { message, head_same, unresolved, dirty, ancestor } => ad::gate(message, *head_same, *unresolved, *dirty, *ancestor, render),
                    Case::Finish { failed, conflicts, undone, oid, head } => ad::finish(*failed, *conflicts, *undone, oid, head, render),
                    Case::Oid7 { oid } => ad::oid7(oid, render),
                    Case::Merged { prev, add } => ad::merged(prev, add, render),
                    Case::Planned { paths } => ad::planned(paths, render),
                    Case::Recover { why, hint } => ad::recover(why, hint, render),
                    Case::Reconcile { kind, stage, dir, reg, link, overlap } => ad::reconcile(*kind, *stage, *dir, *reg, *link, *overlap, render),
                    Case::Settle { has_step, leftover, same, has_head, landed } => ad::settle(*has_step, *leftover, *same, *has_head, *landed, render),
                    Case::Recheck { has_step, leftover, same, has_head, ancestor, squash } => ad::recheck(*has_step, *leftover, *same, *has_head, *ancestor, *squash, render),
                }
            }
        }
    };
}

lane!(hand_lane, ad_hand);
#[cfg(not(llvm))]
lane!(sol_lane, ad_sol);
#[cfg(llvm)]
lane!(sol_lane, ad_ll);

// ---------------------------------------------------------------- perf cells (smoke)
fn hash(i: usize) -> String { let a = (i as u64).wrapping_mul(0x9e3779b97f4a7c15); format!("{a:016x}{:016x}{:08x}", a.rotate_left(17), (a >> 7) as u32) }
fn merged_row(i: usize) -> Row { Row { source: hash(i), result: hash(i + 1), squash: i % 2 == 0, at: "2026-12-09T00:00:00.000Z".into() } }

fn cell(name: &str) -> Case {
    match name {
        "gate_M" => Case::Gate { message: "  Merge the feature branch into main with the updated release notes\n".into(), head_same: true, unresolved: false, dirty: 3, ancestor: false },
        "finish_M" => Case::Finish { failed: false, conflicts: 0, undone: true, oid: Some(hash(7)), head: hash(8) },
        "merged_M" => Case::Merged { prev: (0..100).map(merged_row).collect(), add: merged_row(100) },
        "reconcile_M" => Case::Reconcile { kind: 0, stage: 0, dir: true, reg: Some(true), link: false, overlap: false },
        "settle_tiny" => Case::Settle { has_step: true, leftover: Some(false), same: Some(false), has_head: true, landed: Some(true) },
        "recheck_tiny" => Case::Recheck { has_step: true, leftover: false, same: false, has_head: true, ancestor: false, squash: true },
        other => panic!("unknown cell {other}"),
    }
}

fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut(&Case)) {
    let pool = cell(cell_name);
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..calls { run(black_box(&pool)); }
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
                println!("{}|{}", encode(&hand_lane::exec(&case, true)), encode(&sol_lane::exec(&case, true)));
            }
        }
        Some("perf") => {
            let cell = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            if selected.is_none() || selected == Some("hand") {
                bench("hand", cell, rounds, calls, |case| { black_box(hand_lane::exec(case, false)); });
            }
            if selected.is_none() || selected == Some("pruv") {
                bench("pruv", cell, rounds, calls, |case| { black_box(sol_lane::exec(case, false)); });
            }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}
