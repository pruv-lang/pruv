#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Debug;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::{FromStr, SplitWhitespace};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

fn take<T: FromStr>(fields: &mut SplitWhitespace<'_>) -> T
where T::Err: Debug {
    fields.next().unwrap().parse().unwrap()
}

macro_rules! owned {
    (hand, $n:expr, $items:expr) => { $items.collect::<Vec<_>>() };
    (sol, $n:expr, $items:expr) => {{
        #[cfg(pruv_llvm)]
        {
            let mut buffer = sol::pruv_owned::PruvOwned::with_capacity($n);
            for value in $items {
                buffer.push(value);
            }
            buffer
        }
        #[cfg(not(pruv_llvm))]
        $items.collect::<Vec<_>>()
    }};
}

// The rs/llvm entry records (sol::pruv_elements::*) carry their own enum copies without Debug, and base_status reads
// its record by reference there: print enum fields by variant index and build the lane's own record.
const EMPTY: [&str; 5] = ["Present", "Checking", "Failed", "Unknown", "Extra"];
const LEVEL: [&str; 3] = ["Normal", "Warn", "Danger"];
const CTX_NEXT: [&str; 5] = ["Cap", "Off", "Over", "OverNoCompact", "Normal"];

macro_rules! run_facts {
    (hand, $status:expr, $summarizing:expr, $compacting:expr, $asking:expr) => {
        hand::base_status(hand::RunFacts { status: $status, summarizing: $summarizing, compacting: $compacting, asking: $asking })
    };
    (sol, $status:expr, $summarizing:expr, $compacting:expr, $asking:expr) => {{
        #[cfg(pruv_llvm)]
        {
            use sol::pruv_elements as pe;
            let status = match $status {
                sol::SessionStatus::Stopping => pe::SessionStatus::Stopping,
                sol::SessionStatus::Running => pe::SessionStatus::Running,
                sol::SessionStatus::WaitingApproval => pe::SessionStatus::WaitingApproval,
                sol::SessionStatus::Other => pe::SessionStatus::Other,
            };
            sol::base_status(&pe::RunFacts { status, summarizing: $summarizing, compacting: $compacting, asking: $asking })
        }
        #[cfg(not(pruv_llvm))]
        {
            sol::base_status(sol::RunFacts { status: $status, summarizing: $summarizing, compacting: $compacting, asking: $asking })
        }
    }};
}

macro_rules! cases {
    ($m:ident, $line:expr) => {{
        let mut fields = $line.split_whitespace();
        let result = match fields.next().unwrap() {
            "level" => format!("{:?}", $m::limit_level(take(&mut fields))),
            op @ ("chip" | "top") => {
                let n: usize = take(&mut fields);
                let wins = owned!($m, n, (0..n).map(|_| $m::Win {
                    used_pct: take(&mut fields),
                    passed: take(&mut fields),
                    has_scope: take(&mut fields),
                    pct_order: take(&mut fields),
                }));
                if op == "top" {
                    let top = $m::top_window(wins);
                    if top.found { top.index.to_string() } else {
                        assert_eq!(top.index, 0);
                        "-".to_owned()
                    }
                } else {
                    let chip = $m::chip_view(wins, take(&mut fields), take(&mut fields), take(&mut fields));
                    format!("{}:{}", EMPTY[chip.empty as usize], LEVEL[chip.worst as usize])
                }
            }
            "acct" => format!("{:?}", $m::acct_code($m::AcctFacts {
                logging_in: take(&mut fields),
                needs_login: take(&mut fields),
                top_found: take(&mut fields),
                top_pct: take(&mut fields),
                checking: take(&mut fields),
                error: take(&mut fields),
                has_windows: take(&mut fields),
            })),
            "rows" => {
                let n: usize = take(&mut fields);
                let rows = owned!($m, n, (0..n).map(|_| $m::RunRow {
                    id: take(&mut fields), at_ms: take(&mut fields), active: take(&mut fields),
                }));
                $m::running_rows(rows).as_slice().iter()
                    .map(|r| format!("{}:{}:{}", r.id, r.at_ms, r.active))
                    .collect::<Vec<_>>().join(",")
            }
            "status" => {
                let status = match fields.next().unwrap() {
                    "stopping" => $m::SessionStatus::Stopping,
                    "running" => $m::SessionStatus::Running,
                    "waiting-approval" => $m::SessionStatus::WaitingApproval,
                    "idle" => $m::SessionStatus::Other,
                    value => panic!("unknown session status {value}"),
                };
                let (summarizing, compacting, asking) = (take(&mut fields), take(&mut fields), take(&mut fields));
                format!("{:?}", run_facts!($m, status, summarizing, compacting, asking))
            }
            "context" => {
                let view = $m::context_view(take(&mut fields), take(&mut fields),
                    take(&mut fields), take(&mut fields));
                format!("{}:{}:{}", view.warn, view.danger, CTX_NEXT[view.next as usize])
            }
            value => panic!("unknown case {value}"),
        };
        assert!(fields.next().is_none());
        result
    }};
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, bytes) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> usize) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0usize;
    for _ in 0..rounds {
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for i in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(black_box(i))));
        }
        let ns = start.elapsed().as_nanos();
        let allocations = ALLOCS.load(Relaxed);
        samples.push((ns, allocations));
    }
    samples.sort_unstable();
    let (ns, allocations) = samples[rounds / 2];
    println!("{ns} {allocations} {checksum}");
}


macro_rules! smoke {
    ($m:ident, $cell:expr, $rounds:expr) => {
        match $cell {
            "limit_level" => measure($rounds, 1_000_000, |i| {
                $m::limit_level((i % 121) as u32) as usize
            }),
            "context_view" => measure($rounds, 1_000_000, |i| {
                let view = $m::context_view((i % 300_001) as u64, i % 3 != 0, 120_000, i % 2 == 0);
                (view.next as usize) * 4 + (view.warn as usize) * 2 + view.danger as usize
            }),
            "chip_view" => measure($rounds, 1_000_000, |i| {
                let n = i % 4 + 1;
                let wins = owned!($m, n, (0..n).map(|j| $m::Win {
                    used_pct: ((i + 13 * j) % 121) as u32,
                    passed: (i + j) % 7 == 0,
                    has_scope: (i + j) % 5 == 0,
                    pct_order: (((i + 13 * j) % 121) as f64).to_bits(),
                }));
                let result = $m::chip_view(wins, i % 11 != 0, i % 13 == 0, i % 17 == 0);
                (result.empty as usize) * 3 + result.worst as usize
            }),
            "running_rows" => measure($rounds, 100_000, |i| {
                let n = i % 65;
                let input = owned!($m, n, (0..n).map(|j| $m::RunRow {
                    id: j as u64,
                    at_ms: ((i + 13 * j) % 23) as u64,
                    active: (i + j) % 4 != 0,
                }));
                $m::running_rows(input).as_slice().iter().fold(0usize, |sum, row| {
                    sum.wrapping_mul(31).wrapping_add((row.id + 65 * row.at_ms) as usize)
                })
            }),
            value => panic!("unknown cell {value}"),
        }
    };
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                println!("{}\t{}", cases!(hand, line), cases!(sol, line));
            }
        }
        "perf" => {
            let rounds = args[4].parse().unwrap();
            match args[3].as_str() {
                "hand" => smoke!(hand, args[2].as_str(), rounds),
                "pruv" => smoke!(sol, args[2].as_str(), rounds),
                lane => panic!("unknown lane {lane}"),
            }
        }
        mode => panic!("unknown mode {mode}"),
    }
}
