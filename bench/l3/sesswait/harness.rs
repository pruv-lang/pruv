#![allow(dead_code, unused_imports, unused_variables)]
// LMAP-DN harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

// `0,2,1` or `-` (empty)
fn codes(t: &str) -> Vec<i64> {
    if t == "-" { return Vec::new(); }
    t.split(',').map(|x| x.parse().unwrap()).collect()
}

// One case on one lane: `$m` the module. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        let n = |k: usize| -> i64 { t[k].parse().unwrap() };
        match t[0] {
            "R" => ($m::is_running(n(1)) as i64).to_string(),
            "P" => $m::live_pending(n(1), &codes(t[2])).to_string(),
            "K" => $m::waiting_kind(n(1), n(2), n(3), &codes(t[4]), &codes(t[5])).to_string(),
            "S" => format!("{}|{}", $m::run_block(n(1), n(2), n(3)), $m::attach_slots(n(4))),
            "C" => format!("{}|{}", $m::attachments_per_request(), $m::block_code_count()),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// live_pending / waiting_kind: one running last turn with `n` approvals, none pending but the last (every call scans to
// the end; the last one's kind is a question), M 1,000 approvals x 1,000 calls, L 100,000 x 100 calls.
// run_block / attach_slots: tiny, 1,000,000 calls over a fixed input cycle.
struct Shape { status: Vec<i64>, kind: Vec<i64> }

fn shape(n: usize) -> Shape {
    Shape {
        status: (0..n).map(|k| if k + 1 == n { 0 } else { 1 + (k as i64 % 3) }).collect(),
        kind: (0..n).map(|k| if k + 1 == n { 3 } else { k as i64 % 9 }).collect(),
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $s:expr, $calls:expr, $tag:literal) => {{
        let s: &'static Shape = $s;
        let calls: usize = $calls;
        let tiny: usize = 1_000_000;
        let v: Vec<(String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("live_{}", $tag), calls, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    sum += $m::live_pending(black_box((k % 3) as i64), &s.status) as u64;
                }
                sum
            })),
            (format!("wkind_{}", $tag), calls, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    sum += $m::waiting_kind(black_box(0), black_box(0), black_box((k % 3) as i64), &s.status, &s.kind) as u64;
                }
                sum
            })),
            (format!("block_{}", $tag), tiny, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..tiny {
                    sum += ($m::run_block(black_box((k % 9) as i64 - 1), black_box((k % 2) as i64), black_box((k % 5 == 0) as i64)) + 1) as u64;
                }
                sum
            })),
            (format!("slots_{}", $tag), tiny, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..tiny {
                    sum += $m::attach_slots(black_box((k % 40) as i64 - 4)) as u64;
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, cell: &str) {
    let (n, calls) = match cell {
        "M" => (1_000, 1_000),
        "L" => (100_000, 100),
        _ => panic!("cell M or L"),
    };
    let s: &'static Shape = Box::leak(Box::new(shape(n)));
    // hand and Pruv alternate per lane
    let all: Vec<_> = lanes!(hand, s, calls, "hand").into_iter()
        .zip(lanes!(sol, s, calls, "pruv")).flat_map(|(h, p)| [h, p]).collect();
    for (name, calls, f) in all.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / *calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
