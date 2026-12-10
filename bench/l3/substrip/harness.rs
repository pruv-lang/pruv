#![allow(dead_code)]
// substrip harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds>` times both lanes;
// `mem <cell> <hand|pruv>` prints the allocations and peak heap of one sample. The runner fills @SOL@ and @HAND@.
// Packets (case words, output codes) live only here: enums are printed as their declaration index.
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

const CALLS: usize = 12_000;
const CELLS: [&str; 4] = ["chip_state", "child_rows", "answer_kinds", "worktree_pick"];

// "-" is an absent text, "x<hex>" a present one.
fn text(word: &str) -> Option<String> {
    if word == "-" {
        return None;
    }
    let hex = &word[1..];
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    Some(String::from_utf8(bytes).unwrap())
}

macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::*;
            use super::$m as m;

            fn status(code: i64) -> m::SessionStatus {
                use m::SessionStatus::*;
                [Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown, Idle][code as usize]
            }
            fn stage(code: i64) -> m::WorktreeStage {
                use m::WorktreeStage::*;
                [Creating, Preparing, SetupFailed, Ready, Merging, RecoveryNeeded, Removed, Broken][code as usize]
            }
            fn answer_kind(code: i64) -> Option<m::AnswerKind> {
                use m::AnswerKind::*;
                match code {
                    0 => Some(Plan),
                    1 => Some(Question),
                    2 => Some(Approval),
                    3 => Some(BrowserWait),
                    _ => None,
                }
            }
            fn kinds_of(mask: i64) -> Option<m::AnswerKinds> {
                if mask == 0 {
                    return None;
                }
                Some(m::AnswerKinds { plan: mask & 1 != 0, question: mask & 2 != 0, approval: mask & 4 != 0,
                    browser_wait: mask & 8 != 0 })
            }
            fn record(id: String, merged: usize) -> m::WorktreeRecord {
                m::WorktreeRecord { id, kind: m::WorktreeKind::Worktree, out_of_root: false,
                    stage: m::WorktreeStage::Ready, merged }
            }

            pub fn case(w: &[&str]) -> String {
                let num = |i: usize| w[i].parse::<i64>().unwrap();
                let b = |i: usize| num(i) != 0;
                match w[0] {
                    "C" => {
                        let parent = text(w[1]).unwrap();
                        let n = num(2) as usize;
                        let rows: Vec<m::SessionLink> = (0..n)
                            .map(|i| m::SessionLink { parent_id: text(w[3 + i]), temporary: b(3 + n + i) }).collect();
                        let out: Vec<String> = m::child_rows(&rows, &parent).iter().map(|v| v.to_string()).collect();
                        format!("[{}]", out.join(","))
                    }
                    "A" => {
                        let session = text(w[1]).unwrap();
                        let n = num(2) as usize;
                        let rows: Vec<m::AttentionRow> = (0..n)
                            .map(|i| m::AttentionRow { session_id: text(w[3 + i]), kind: answer_kind(num(3 + n + i)) })
                            .collect();
                        match m::answer_kinds(&rows, &session) {
                            None => "-".to_string(),
                            Some(k) => (i64::from(k.plan) + 2 * i64::from(k.question) + 4 * i64::from(k.approval)
                                + 8 * i64::from(k.browser_wait)).to_string(),
                        }
                    }
                    "W" => {
                        let id = text(w[1]);
                        let n = num(2) as usize;
                        let rows: Vec<m::WorktreeRecord> = (0..n).map(|i| record(text(w[3 + i]).unwrap(), 0)).collect();
                        match m::worktree_pick(&rows, &id) {
                            None => "-1".to_string(),
                            Some(i) => i.to_string(),
                        }
                    }
                    "R" => u8::from(m::sub_running(status(num(1)), b(2))).to_string(),
                    "M" => {
                        let found = if w[1] == "-" { None } else {
                            let kind = if num(1) == 0 { m::WorktreeKind::Worktree } else { m::WorktreeKind::Copy };
                            Some(m::WorktreeRecord { id: "w".to_string(), kind, out_of_root: b(2), stage: stage(num(3)),
                                merged: 0 })
                        };
                        u8::from(m::mergeable(&found)).to_string()
                    }
                    "S" => {
                        let input = m::ChipInput { status: status(num(1)), asking: b(2), open_question: b(3),
                            compacting: b(4), summarizing: b(5), delegating: b(9), queued: b(10), held: b(11) };
                        let kinds = if b(6) { kinds_of(num(8)) } else { None };
                        let found = if b(7) { Some(record("w".to_string(), num(12) as usize)) } else { None };
                        let chip = m::chip_state(input, kinds, &found);
                        (chip.dot as i64 * 100 + chip.text as i64).to_string()
                    }
                    other => panic!("Unknown case {other}"),
                }
            }

            pub struct Data {
                sessions: Vec<m::SessionLink>,
                items: Vec<m::AttentionRow>,
                records: Vec<m::WorktreeRecord>,
                queries: Vec<String>,
                ids: Vec<Option<String>>,
                found: [Option<m::WorktreeRecord>; 3],
            }

            pub fn data() -> Data {
                let id = |i: usize| format!("id-{}", i % 43);
                Data {
                    sessions: (0..200).map(|i| m::SessionLink { parent_id: Some(id(i)), temporary: i % 3 == 0 }).collect(),
                    items: (0..200).map(|i| m::AttentionRow { session_id: Some(id(i)), kind: answer_kind((i % 5) as i64) })
                        .collect(),
                    records: (0..200).map(|i| record(id(i), i % 2)).collect(),
                    queries: (0..60).map(|i| format!("id-{i}")).collect(),
                    ids: (0..60).map(|i| Some(format!("id-{i}"))).collect(),
                    found: [None, Some(record("w".to_string(), 0)), Some(record("w".to_string(), 1))],
                }
            }

            pub fn sample(d: &Data, cell: &str) -> usize {
                let mut sum = 0usize;
                match cell {
                    "chip_state" => {
                        for i in 0..CALLS {
                            let i = black_box(i);
                            let input = m::ChipInput { status: status((i % 8) as i64), asking: i % 3 == 0,
                                open_question: i % 11 == 0, compacting: i % 7 == 0, summarizing: i % 5 == 0,
                                delegating: false, queued: false, held: false };
                            let kinds = if i % 2 == 0 { kinds_of((i % 16) as i64) } else { None };
                            let found = if i % 3 == 1 { &d.found[1 + i % 2] } else { &d.found[0] };
                            let chip = black_box(m::chip_state(input, kinds, black_box(found)));
                            sum += chip.dot as usize * 100 + chip.text as usize;
                        }
                    }
                    "child_rows" => {
                        for i in 0..CALLS {
                            let i = black_box(i);
                            let rows = m::child_rows(black_box(&d.sessions), black_box(d.queries[i % 60].as_str()));
                            sum += black_box(rows.iter().sum::<usize>());
                        }
                    }
                    "answer_kinds" => {
                        for i in 0..CALLS {
                            let i = black_box(i);
                            let found = m::answer_kinds(black_box(&d.items), black_box(d.queries[i % 60].as_str()));
                            sum += match black_box(found) {
                                None => 0,
                                Some(k) => 1 + usize::from(k.plan) + 2 * usize::from(k.browser_wait),
                            };
                        }
                    }
                    "worktree_pick" => {
                        for i in 0..CALLS {
                            let i = black_box(i);
                            let found = m::worktree_pick(black_box(&d.records), black_box(&d.ids[i % 60]));
                            sum += match black_box(found) { None => 0, Some(at) => at + 1 };
                        }
                    }
                    other => panic!("Unknown cell {other}"),
                }
                sum
            }
        }
    };
}

lane!(hand_lane, hand);
#[cfg(pruv)]
lane!(pruv_lane, sol);

#[cfg(pruv)]
fn perf(rounds: usize) {
    let (h, p) = (hand_lane::data(), pruv_lane::data());
    for cell in CELLS {
        let time = |pruv: bool| {
            let start = Instant::now();
            let sum = if pruv { pruv_lane::sample(&p, cell) } else { hand_lane::sample(&h, cell) };
            (start.elapsed().as_nanos(), sum)
        };
        assert_eq!(time(false).1, time(true).1);
        let (mut hand, mut pruv) = (Vec::new(), Vec::new());
        for round in 0..rounds {
            let (a, b) = if round % 2 == 0 {
                let a = time(false);
                (a, time(true))
            } else {
                let b = time(true);
                (time(false), b)
            };
            assert_eq!(a.1, b.1);
            hand.push(a.0);
            pruv.push(b.0);
        }
        hand.sort_unstable();
        pruv.sort_unstable();
        println!("{cell} {} {}", hand[rounds / 2], pruv[rounds / 2]);
    }
}

#[cfg(pruv)]
fn mem(cell: &str, pruv: bool) {
    fn measure(run: impl FnOnce() -> usize) {
        let (allocs, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
        PEAK.store(live, Ordering::Relaxed);
        black_box(run());
        println!("{} {}", ALLOCS.load(Ordering::Relaxed) - allocs, PEAK.load(Ordering::Relaxed) - live);
    }
    if pruv {
        let d = pruv_lane::data();
        measure(|| pruv_lane::sample(&d, cell));
    } else {
        let d = hand_lane::data();
        measure(|| hand_lane::sample(&d, cell));
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(pruv)]
    match args[1].as_str() {
        "perf" => return perf(args[2].parse().unwrap()),
        "mem" => return mem(&args[2], args[3] == "pruv"),
        _ => {}
    }
    assert_eq!(args[1], "cases");
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let w: Vec<&str> = line.split(' ').collect();
        let hand = hand_lane::case(&w);
        #[cfg(pruv)]
        println!("{hand}|{}", pruv_lane::case(&w));
        #[cfg(not(pruv))]
        println!("{hand}");
    }
}
