#![allow(dead_code)]
// `cases FILE` prints `<hand>\t<pruv>` per case; `perf ROUNDS CELL` times both lanes; `mem CELL SHAPE LANE` runs one
// lane once so the runner can read the max RSS of that process.
// A case line is `parents temporary root clear exists failAt` (`-` = no parent / no failing save, lists are
// comma-joined) or `P failAt` for an empty target list. Rows are converted to the hand / Pruv types only here.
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
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(layout.size() as u64, Ordering::Relaxed) + layout.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn optional(word: &str) -> Option<usize> {
    if word == "-" { None } else { Some(word.parse().unwrap()) }
}

macro_rules! lane_fns {
    ($module:ident, $case:ident, $nodes:ident, $verdict:ident) => {
        fn $nodes(parent: &[Option<usize>], temporary: &[bool]) -> Vec<$module::Node> {
            parent.iter().zip(temporary).map(|(&parent, &temporary)| $module::Node { parent, temporary }).collect()
        }

        fn $verdict(v: $module::MoveVerdict) -> (&'static str, u64) {
            match v {
                $module::MoveVerdict::Apply => ("Apply", 0),
                $module::MoveVerdict::Missing => ("Missing", 1),
                $module::MoveVerdict::Clear => ("Clear", 2),
            }
        }

        fn $case(words: &[&str]) -> String {
            if words[0] == "P" {
                return format!("{}|1", $module::applied_prefix(0, optional(words[1])));
            }
            let parent: Vec<_> = words[0].split(',').map(optional).collect();
            let temporary: Vec<_> = words[1].split(',').map(|w| w == "1").collect();
            let nodes = $nodes(&parent, &temporary);
            let order = $module::descendants(&nodes, words[2].parse().unwrap());
            let verdict = $verdict($module::move_verdict(words[3] == "1", words[4] == "1")).0;
            let missing = verdict == "Missing";
            let count = if missing { 0 } else { $module::applied_prefix(order.len(), optional(words[5])) };
            let order = order.iter().map(usize::to_string).collect::<Vec<_>>().join(",");
            format!("{order}|{verdict}|{count}|{}", u8::from(!missing))
        }
    };
}
lane_fns!(hand, case_hand, nodes_hand, verdict_hand);
lane_fns!(sol, case_sol, nodes_sol, verdict_sol);

/// Runs `run` once to warm up, then `rounds` timed rounds. Allocations and peak heap are per round, above the bytes
/// that were live before the rounds (the inputs).
fn measure(name: &str, cell: &str, rounds: usize, calls: usize, mut run: impl FnMut() -> u64) {
    black_box(run());
    let mut times = Vec::with_capacity(rounds);
    let before = ALLOCS.load(Ordering::Relaxed);
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let mut check = 0;
    for _ in 0..rounds {
        let start = Instant::now();
        check = black_box(run());
        times.push(start.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - before) / rounds as u64;
    let peak = PEAK.load(Ordering::Relaxed) - base;
    times.sort_unstable();
    let median = times[rounds / 2];
    println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"calls\":{calls},\"median_ns\":{median},\"per_call_ns\":{:.2},\"allocs_per_round\":{allocs},\"peak_bytes\":{peak},\"check\":{check}}}",
        median as f64 / calls as f64);
}

/// `only` is None for both lanes, or Some((shape, lane)) for a memory run of one lane.
fn perf(rounds: usize, cell: &str, only: Option<(&str, &str)>) {
    let (n, calls) = match cell {
        "M" => (256, 64),
        "L" => (4096, 4),
        _ => panic!("cell M or L"),
    };
    let wanted = |shape: &str, lane: &str| only.map_or(true, |o| o == (shape, lane));
    let temporary = vec![false; n];
    for shape in ["chain", "wide", "cycle"] {
        let mut parent: Vec<Option<usize>> = (0..n).map(|i| i.checked_sub(1)).collect();
        match shape {
            "wide" => parent[1..].fill(Some(0)),
            "cycle" => parent[0] = Some(n - 1),
            _ => {}
        }
        if only.is_none() {
            println!("{{\"shape\":\"{shape}\"}}");
        }
        macro_rules! walk {
            ($module:ident, $nodes:ident) => {
                if wanted(shape, stringify!($module)) {
                    let nodes = $nodes(&parent, &temporary);
                    measure(concat!("desc_", stringify!($module)), cell, rounds, calls, || {
                        let mut check = 0;
                        for _ in 0..calls {
                            let out = $module::descendants(black_box(&nodes), black_box(0));
                            let out = black_box(out);
                            check += (out.len() + out.last().copied().unwrap_or(0)) as u64;
                        }
                        check
                    })
                }
            };
        }
        walk!(hand, nodes_hand);
        walk!(sol, nodes_sol);
    }
    let calls = 100_000;
    if only.is_none() {
        println!("{{\"shape\":\"tiny\"}}");
    }
    macro_rules! tiny {
        ($module:ident, $verdict:ident) => {
            if wanted("tiny", stringify!($module)) {
                measure(concat!("tiny_", stringify!($module)), cell, rounds, calls, || {
                    let mut check = 0;
                    for i in 0..calls {
                        let verdict = $module::move_verdict(black_box(i % 2 == 0), black_box(i % 3 == 0));
                        let prefix = $module::applied_prefix(black_box(10), black_box((i % 13).checked_sub(1)));
                        check += $verdict(verdict).1 + prefix as u64;
                    }
                    check
                })
            }
        };
    }
    tiny!(hand, verdict_hand);
    tiny!(sol, verdict_sol);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let cases = std::fs::read_to_string(&args[2]).unwrap();
            for line in cases.lines() {
                let words: Vec<_> = line.split_ascii_whitespace().collect();
                println!("{}\t{}", case_hand(&words), case_sol(&words));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], None),
        "mem" => perf(1, &args[2], Some((&args[3], &args[4]))),
        _ => panic!("usage: cases FILE | perf ROUNDS CELL | mem CELL SHAPE LANE"),
    }
}
