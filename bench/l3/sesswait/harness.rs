#![allow(dead_code, unused_imports, unused_variables)]
// LMAP-DN / LMAP-ABL harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L|T>` times both
// lanes; `rss <cell> <hand|pruv>` runs one lane's calls once and prints the process max RSS. The codes of the case
// lines (README.md) are turned into each module's enums and records only here.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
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

// getrusage(RUSAGE_SELF).ru_maxrss: KiB on Linux, bytes on macOS
extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
fn max_rss() -> i64 { let mut u = [0i64; 18]; unsafe { getrusage(0, &mut u) }; u[4] }

// `0,2,1` or `-` (empty)
fn codes(t: &str) -> Vec<usize> {
    if t == "-" { return Vec::new(); }
    t.split(',').map(|x| x.parse().unwrap()).collect()
}

// The code tables of one module, in README order.
macro_rules! tables {
    ($lane:ident, $m:ident) => {
        mod $lane {
            use super::$m::*;
            pub const TURN: [TurnStatus; 7] = [TurnStatus::Running, TurnStatus::WaitingApproval, TurnStatus::Stopping,
                TurnStatus::Completed, TurnStatus::Failed, TurnStatus::Interrupted, TurnStatus::Unknown];
            pub const STATUS: [ApprovalStatus; 4] = [ApprovalStatus::Pending, ApprovalStatus::Accepted,
                ApprovalStatus::Declined, ApprovalStatus::Expired];
            pub const KIND: [ApprovalKind; 9] = [ApprovalKind::Command, ApprovalKind::FileChange, ApprovalKind::Question,
                ApprovalKind::Elicitation, ApprovalKind::BrowserOrigin, ApprovalKind::BrowserHandoff,
                ApprovalKind::BrowserAction, ApprovalKind::McpTool, ApprovalKind::AppAction];
            pub const TERM: [TerminalState; 4] = [TerminalState::Working, TerminalState::Waiting, TerminalState::Asking,
                TerminalState::Ended];
            pub const BLOCK: [RunBlock; 8] = [RunBlock::Foreign, RunBlock::RestartRequired, RunBlock::Folder,
                RunBlock::EngineRetired, RunBlock::EngineUnknown, RunBlock::ResultUnknown, RunBlock::Ending, RunBlock::Storage];

            // -1: no turn
            pub fn turn(code: i64) -> Option<TurnStatus> { usize::try_from(code).ok().map(|k| TURN[k]) }
            pub fn approvals(status: &str, kind: &str) -> Vec<Approval> {
                let (s, k) = (super::codes(status), super::codes(kind));
                assert_eq!(s.len(), k.len());
                s.iter().zip(&k).map(|(&s, &k)| Approval { status: STATUS[s], kind: KIND[k] }).collect()
            }
            // `-` no terminal, `n` a terminal without state, else the state code
            pub fn terminal(t: &str) -> Option<Terminal> {
                match t {
                    "-" => None,
                    "n" => Some(Terminal { state: None }),
                    s => Some(Terminal { state: Some(TERM[s.parse::<usize>().unwrap()]) }),
                }
            }
            pub fn index(r: Option<usize>) -> String { r.map_or(-1, |i| i as i64).to_string() }
            pub fn waiting(r: Option<WaitingKind>) -> String {
                match r { None => "0", Some(WaitingKind::Approval) => "1", Some(WaitingKind::Question) => "2" }.to_string()
            }
            pub fn block(r: Option<RunBlock>) -> i64 {
                match r { None => -1, Some(b) => BLOCK.iter().position(|&x| x == b).unwrap() as i64 }
            }
        }
    };
}
tables!(th, hand);
tables!(tp, sol);

// One case on one lane: `$m` the module, `$t` its tables. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $t:ident, $line:expr) => {{
        let f: Vec<&str> = $line.split(' ').collect();
        let n = |k: usize| -> i64 { f[k].parse().unwrap() };
        match f[0] {
            // status -1 (no turn): the host does not ask, nothing runs
            "R" => ($t::turn(n(1)).map_or(false, $m::is_running) as i64).to_string(),
            "P" => {
                let status = f[2];
                let kind = if status == "-" { "-".to_string() } else { vec!["0"; status.split(',').count()].join(",") };
                $t::index($m::live_pending($t::turn(n(1)), &$t::approvals(status, &kind)))
            }
            "K" => $t::waiting($m::waiting_kind($t::terminal(f[1]), $t::turn(n(2)), &$t::approvals(f[3], f[4]))),
            "S" => {
                let locked = usize::try_from(n(1)).ok().map(|k| $t::BLOCK[k]);
                format!("{}|{}", $t::block($m::run_block(locked, n(2) != 0, n(3) != 0)), $m::attach_slots(n(4)))
            }
            "C" => format!("{}|{}", $m::attachments_per_request(), $t::BLOCK.len()),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// live_pending / waiting_kind: one running last turn with `n` approvals, none pending but the last (every call scans to
// the end; the last one's kind is a question), M 1,000 approvals x 1,000 calls, L 100,000 x 100 calls. T: waiting_kind
// on one approval, 1,000,000 calls.
// run_block / attach_slots: tiny, 1,000,000 calls over a fixed input cycle.
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

type Lane = (&'static str, usize, Box<dyn Fn() -> u64>);

macro_rules! lanes {
    ($m:ident, $t:ident, $cell:expr) => {{
        let cell: &str = $cell;
        let (n, calls): (usize, usize) = match cell {
            "M" => (1_000, 1_000),
            "L" => (100_000, 100),
            "T" => (1, 1_000_000),
            _ => panic!("cell M, L or T"),
        };
        let a: &'static Vec<$m::Approval> = Box::leak(Box::new((0..n).map(|k| $m::Approval {
            status: $t::STATUS[if k + 1 == n { 0 } else { 1 + k % 3 }],
            kind: $t::KIND[if k + 1 == n { 3 } else { k % 9 }],
        }).collect()));
        let tiny: usize = 1_000_000;
        let wkind: Lane = ("wkind", calls, Box::new(move || {
            let mut sum = 0u64;
            for k in 0..calls {
                let r = $m::waiting_kind(black_box(None), black_box(Some($t::TURN[k % 3])), a);
                sum += match r { None => 0, Some($m::WaitingKind::Approval) => 1, Some($m::WaitingKind::Question) => 2 };
            }
            sum
        }));
        let mut v: Vec<Lane> = vec![wkind];
        if cell != "T" {
            v.push(("live", calls, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    sum += $m::live_pending(black_box(Some($t::TURN[k % 3])), a).map_or(0, |i| i as u64 + 1);
                }
                sum
            })));
            v.push(("block", tiny, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..tiny {
                    let locked = black_box(if k % 9 == 0 { None } else { Some($t::BLOCK[k % 9 - 1]) });
                    sum += match $m::run_block(locked, black_box(k % 2 == 1), black_box(k % 5 == 0)) { None => 0, Some(b) => b as u64 + 1 };
                }
                sum
            })));
            v.push(("slots", tiny, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..tiny {
                    sum += $m::attach_slots(black_box((k % 40) as i64 - 4)) as u64;
                }
                sum
            })));
        }
        v
    }};
}

fn perf(rounds: usize, cell: &str) {
    // hand and Pruv alternate per lane
    for (h, p) in lanes!(hand, th, cell).into_iter().zip(lanes!(sol, tp, cell)) {
        for (side, (name, calls, f)) in [("hand", h), ("pruv", p)] {
            black_box(f());
            let mut times = Vec::with_capacity(rounds);
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let live0 = LIVE.load(Ordering::Relaxed);
            PEAK.store(live0, Ordering::Relaxed);
            let mut sum = 0;
            for _ in 0..rounds {
                let t = Instant::now();
                sum = black_box(f());
                times.push(t.elapsed().as_nanos());
            }
            let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
            let peak = PEAK.load(Ordering::Relaxed) - live0;
            let m = median(times);
            println!("{{\"lane\":\"{name}_{side}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{allocs},\"peak_bytes\":{peak},\"check\":{sum}}}",
                m as f64 / calls as f64);
        }
    }
}

fn rss(cell: &str, side: &str) {
    let lanes: Vec<Lane> = if side == "hand" { lanes!(hand, th, cell) } else { lanes!(sol, tp, cell) };
    for (_, _, f) in lanes.iter() { black_box(f()); }
    println!("{}", max_rss());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, th, line), case!(sol, tp, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        "rss" => rss(&args[2], &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L|T> | rss <cell> <hand|pruv>"),
    }
}
