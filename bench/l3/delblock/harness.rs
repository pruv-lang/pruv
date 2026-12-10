#![allow(dead_code, unused_imports, unused_variables)]
// LMAP-DT / LMAP-ABM harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L|T>` times both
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

// `<hex>,<hex>` (`_` an empty id) or `-` (no attachments)
fn ids(t: &str) -> Vec<String> {
    if t == "-" { return Vec::new(); }
    t.split(',').map(|h| {
        if h == "_" { return String::new(); }
        let b: Vec<u8> = (0..h.len()).step_by(2).map(|k| u8::from_str_radix(&h[k..k + 2], 16).unwrap()).collect();
        String::from_utf8(b).unwrap()
    }).collect()
}

fn enc(v: &[usize]) -> String {
    if v.is_empty() { return "-".into(); }
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

// The code tables of one module, in README order.
macro_rules! tables {
    ($lane:ident, $m:ident) => {
        mod $lane {
            use super::$m::*;
            pub const TURN: [TurnStatus; 7] = [TurnStatus::Running, TurnStatus::WaitingApproval, TurnStatus::Stopping,
                TurnStatus::Completed, TurnStatus::Failed, TurnStatus::Interrupted, TurnStatus::Unknown];
            pub const COMP: [CompStatus; 5] = [CompStatus::Running, CompStatus::Completed, CompStatus::Failed,
                CompStatus::Interrupted, CompStatus::Unknown];
            pub const DELEG: [DelegStatus; 7] = [DelegStatus::Running, DelegStatus::Completed, DelegStatus::Failed,
                DelegStatus::Timeout, DelegStatus::Stopped, DelegStatus::Interrupted, DelegStatus::Unknown];

            pub fn compactions(status: &[usize], restart: &[usize], kind: &[usize]) -> Vec<Compaction> {
                assert!(status.len() == restart.len() && status.len() == kind.len());
                (0..status.len()).map(|k| Compaction { status: COMP[status[k]], restart: restart[k] != 0,
                    kind: if kind[k] != 0 { Some(CompKind::Summary) } else { None } }).collect()
            }
            pub fn turns(status: &[usize]) -> Vec<Turn> { status.iter().map(|&s| Turn { status: TURN[s] }).collect() }
            pub fn delegations(status: &[usize]) -> Vec<Delegation> {
                status.iter().map(|&s| Delegation { status: DELEG[s] }).collect()
            }
            pub fn files(ids: Vec<String>, copy: &[usize]) -> Vec<Attachment> {
                assert_eq!(ids.len(), copy.len());
                ids.into_iter().zip(copy)
                    .map(|(id, &c)| Attachment { id, mode: if c != 0 { Mode::Copy } else { Mode::Reference } }).collect()
            }
            // 0 none, else deleteBlocker's order from 1
            pub fn block(r: Option<DeleteBlock>) -> u64 {
                match r {
                    None => 0,
                    Some(DeleteBlock::Backup) => 1,
                    Some(DeleteBlock::Importing) => 2,
                    Some(DeleteBlock::Preparing) => 3,
                    Some(DeleteBlock::RestartSummary) => 4,
                    Some(DeleteBlock::HandoffSummary) => 5,
                    Some(DeleteBlock::Compacting) => 6,
                    Some(DeleteBlock::Running) => 7,
                    Some(DeleteBlock::Delegation) => 8,
                    Some(DeleteBlock::PendingResult) => 9,
                }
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
        let b = |k: usize| -> bool { f[k] != "0" };
        match f[0] {
            "D" => {
                let state = $m::DeleteState { backing_up: b(1), importing: b(2), preparing: b(3), active: b(7),
                    delegation_running: b(10), pending_result: b(11) };
                let r = $m::delete_block(state, &$t::compactions(&codes(f[4]), &codes(f[5]), &codes(f[6])),
                    &$t::turns(&codes(f[8])), &$t::delegations(&codes(f[9])));
                $t::block(r).to_string()
            }
            "F" => enc($m::kept_files(&$t::files(ids(f[1]), &codes(f[2]))).as_slice()),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// delete_block: no flag set, `n` compactions none running, `n` turns with only the last one running (every call walks
// both lists to the end), M 1,000 x 1,000 calls, L 100,000 x 100 calls. T: everything empty, no flag, 1,000,000 calls.
// kept_files: `n` attachments, ids `File-<k mod n/2>.PNG` in mixed case (every id has upper-case bytes, each lower-case
// key seen about twice), 3 of 4 copy mode; M 1,000 x 1,000 calls, L 100,000 x 10 calls.
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

type Lane = (&'static str, usize, Box<dyn Fn() -> u64>);

macro_rules! lanes {
    ($m:ident, $t:ident, $cell:expr) => {{
        let cell: &str = $cell;
        let (n, calls, fcalls): (usize, usize, usize) = match cell {
            "M" => (1_000, 1_000, 1_000),
            "L" => (100_000, 100, 10),
            "T" => (0, 1_000_000, 0),
            _ => panic!("cell M, L or T"),
        };
        let comp: &'static Vec<$m::Compaction> = Box::leak(Box::new((0..n).map(|k| $m::Compaction {
            status: $t::COMP[1 + k % 4], restart: k % 2 == 1,
            kind: if k % 3 == 0 { Some($m::CompKind::Summary) } else { None },
        }).collect()));
        let turns: &'static Vec<$m::Turn> = Box::leak(Box::new((0..n).map(|k| $m::Turn {
            status: $t::TURN[if k + 1 == n { 1 } else { 3 + k % 4 }] }).collect()));
        let delegs: &'static Vec<$m::Delegation> = Box::leak(Box::new((0..if n == 0 { 0 } else { 8 }).map(|k| $m::Delegation {
            status: $t::DELEG[1 + k % 6] }).collect()));
        let files: &'static Vec<$m::Attachment> = Box::leak(Box::new((0..n).map(|k| {
            let s = format!("File-{}.png", k % (n / 2));
            $m::Attachment { id: if k % 2 == 0 { s.to_uppercase() } else { s.replace("png", "PNG") },
                mode: if k % 4 != 3 { $m::Mode::Copy } else { $m::Mode::Reference } }
        }).collect()));
        let block: Lane = ("block", calls, Box::new(move || {
            let mut sum = 0u64;
            for _ in 0..calls {
                let no = black_box(false);
                let state = $m::DeleteState { backing_up: no, importing: no, preparing: no, active: no,
                    delegation_running: no, pending_result: no };
                sum += $t::block($m::delete_block(state, comp, turns, delegs));
            }
            sum
        }));
        let mut v: Vec<Lane> = vec![block];
        if cell != "T" {
            v.push(("kept", fcalls, Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..fcalls {
                    let k = $m::kept_files(black_box(files));
                    let r = k.as_slice();
                    sum += r.len() as u64 + r[r.len() - 1] as u64;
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
