#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn ints(word: &str) -> Vec<i64> {
    word.split(',').map(|s| s.parse().unwrap()).collect()
}

macro_rules! check_case {
    ($module:ident, $words:expr) => {{
        let words = $words;
        if words[0] == "P" {
            format!("{}|1", $module::applied_prefix(0, words[1].parse().unwrap()))
        } else {
            let parent = ints(words[0]);
            let temporary = ints(words[1]);
            let root = words[2].parse::<usize>().unwrap();
            let order = $module::descendants(&parent, &temporary, root);
            let verdict = $module::move_verdict(words[3] == "1", words[4] == "1");
            let changed = i64::from(verdict != 1);
            let count = if verdict == 1 {
                0
            } else {
                $module::applied_prefix(order.as_slice().len() as i64, words[5].parse().unwrap())
            };
            let order = order.as_slice().iter().map(i64::to_string).collect::<Vec<_>>().join(",");
            format!("{order}|{verdict}|{count}|{changed}")
        }
    }};
}

fn measure(name: &str, cell: &str, rounds: usize, calls: usize, mut run: impl FnMut() -> u64) {
    black_box(run());
    let mut times = Vec::with_capacity(rounds);
    let before = ALLOCS.load(Ordering::Relaxed);
    let mut check = 0;
    for _ in 0..rounds {
        let start = Instant::now();
        check = black_box(run());
        times.push(start.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - before) / rounds as u64;
    times.sort_unstable();
    let median = times[rounds / 2];
    println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"calls\":{calls},\"median_ns\":{median},\"per_call_ns\":{:.2},\"allocs_per_round\":{allocs},\"check\":{check}}}",
        median as f64 / calls as f64);
}

fn perf(rounds: usize, cell: &str) {
    let (n, calls) = match cell {
        "M" => (256, 64),
        "L" => (4096, 4),
        _ => panic!("cell M or L"),
    };
    let temporary = vec![0; n];
    for shape in ["chain", "wide", "cycle"] {
        let mut parent: Vec<i64> = (0..n).map(|i| i as i64 - 1).collect();
        match shape {
            "wide" => parent[1..].fill(0),
            "cycle" => parent[0] = n as i64 - 1,
            _ => {}
        }
        macro_rules! walk {
            ($module:ident) => {
                measure(concat!("desc_", stringify!($module)), cell, rounds, calls, || {
                    let mut check = 0;
                    for _ in 0..calls {
                        let out = $module::descendants(black_box(&parent), black_box(&temporary), black_box(0));
                        let out = black_box(out.as_slice());
                        check += (out.len() as i64 + out.last().copied().unwrap_or(-1)) as u64;
                    }
                    check
                })
            };
        }
        println!("{{\"shape\":\"{shape}\"}}");
        walk!(hand);
        walk!(sol);
    }
    let calls = 100_000;
    macro_rules! tiny {
        ($module:ident) => {
            measure(concat!("tiny_", stringify!($module)), cell, rounds, calls, || {
                let mut check = 0;
                for i in 0..calls {
                    check += ($module::move_verdict(black_box(i % 2 == 0), black_box(i % 3 == 0))
                        + $module::applied_prefix(black_box(10), black_box((i % 13) as i64 - 1))) as u64;
                }
                check
            })
        };
    }
    println!("{{\"shape\":\"tiny\"}}");
    tiny!(hand);
    tiny!(sol);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let cases = std::fs::read_to_string(&args[2]).unwrap();
            for line in cases.lines() {
                let words: Vec<_> = line.split_ascii_whitespace().collect();
                println!("{}\t{}", check_case!(hand, &words), check_case!(sol, &words));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases FILE | perf ROUNDS CELL"),
    }
}
