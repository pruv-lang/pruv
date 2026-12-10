#![allow(dead_code)]
// `cases` reads rows on stdin and prints `<hand>|<pruv>`; `bench <lane> <cell>` prints ns per call; `mem <lane> <cell>`
// prints allocations and peak heap of one call. Rows: `H <candidates>` (`len:within` comma list), `S <session>`,
// `B <sessions>`; a session is `temporary terminal owner` as three characters with owner U / s (same name) /
// r (renamed) / P / O; `-` is an empty list. Packets exist only here.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(n: usize) {
    let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
    PEAK.fetch_max(now, Ordering::Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        grow(n);
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn list(field: &str) -> impl Iterator<Item = &str> {
    field.split(',').filter(|item| *item != "-")
}

macro_rules! port {
    ($name:ident, $port:ident) => {
        mod $name {
            use super::$port as p;
            use super::*;

            fn row(item: &str) -> p::Row {
                let c = item.as_bytes();
                let owner = match c[2] {
                    b'U' => p::Owner::Unsynced,
                    b's' => p::Owner::Device(true),
                    b'r' => p::Owner::Device(false),
                    b'P' => p::Owner::Previous,
                    b'O' => p::Owner::Other,
                    _ => panic!("owner"),
                };
                p::Row { temporary: c[0] == b'1', terminal: c[1] == b'1', owner }
            }

            fn show(stamp: &p::Stamp) -> char {
                match stamp { p::Stamp::Skip => 'S', p::Stamp::Write => 'W' }
            }

            pub fn case(op: &str, field: &str) -> String {
                match op {
                    "H" => {
                        let projects: Vec<p::Candidate> = list(field).map(|item| {
                            let (len, within) = item.split_once(':').unwrap();
                            p::Candidate { path_len: len.parse().unwrap(), within: within == "1" }
                        }).collect();
                        match p::home_pick(&projects) { None => "-".to_string(), Some(i) => i.to_string() }
                    }
                    "S" => {
                        let r = row(field);
                        show(&p::stamp(r.temporary, r.terminal, r.owner)).to_string()
                    }
                    "B" => {
                        let rows: Vec<p::Row> = list(field).map(row).collect();
                        p::stamp_batch(&rows).iter().map(show).collect()
                    }
                    _ => panic!("unknown case {op}"),
                }
            }

            // L: 10,000 projects, six in seven contain the target, lengths grow; M: 10,000 sessions of mixed kinds.
            pub fn bench(cell: &str, mem: bool) -> String {
                let projects: Vec<p::Candidate> = (0..10_000usize)
                    .map(|i| p::Candidate { path_len: 10 + i / 3, within: i % 7 != 0 }).collect();
                let rows: Vec<p::Row> = (0..10_000usize).map(|i| {
                    let owner = if i % 3 == 0 {
                        p::Owner::Unsynced
                    } else if i % 5 < 3 {
                        p::Owner::Device(i % 2 == 0)
                    } else if i % 5 == 3 {
                        p::Owner::Previous
                    } else {
                        p::Owner::Other
                    };
                    p::Row { temporary: i % 11 == 0, terminal: i % 13 == 0, owner }
                }).collect();
                match cell {
                    "home_pick-L" => measure(mem, 2_000, || { black_box(p::home_pick(black_box(&projects))); }),
                    "stamp_batch-M" => measure(mem, 500, || { black_box(p::stamp_batch(black_box(&rows))); }),
                    "stamp-tiny" => measure(mem, 5_000_000, || {
                        black_box(p::stamp(black_box(false), black_box(false), black_box(p::Owner::Device(false))));
                    }),
                    _ => panic!("unknown smoke cell"),
                }
            }
        }
    };
}
port!(hand_port, hand);
port!(sol_port, sol);

// bench: ns per call over `repeats`; mem: allocations and peak heap above the prepared inputs for one call.
fn measure(mem: bool, repeats: u32, mut body: impl FnMut()) -> String {
    if mem {
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let before = ALLOCS.load(Ordering::Relaxed);
        body();
        return format!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - before,
            PEAK.load(Ordering::Relaxed) - base);
    }
    body();
    let start = Instant::now();
    for _ in 0..repeats { body(); }
    (start.elapsed().as_nanos() as f64 / f64::from(repeats)).to_string()
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                let (op, field) = line.split_once('\t').unwrap();
                println!("{}|{}", hand_port::case(op, field), sol_port::case(op, field));
            }
        }
        mode @ ("bench" | "mem") => {
            let cell = args[3].as_str();
            println!("{}", match args[2].as_str() {
                "hand" => hand_port::bench(cell, mode == "mem"),
                "pruv" => sol_port::bench(cell, mode == "mem"),
                _ => panic!("unknown smoke lane"),
            });
        }
        _ => panic!("usage: cases | bench <lane> <cell> | mem <lane> <cell>"),
    }
}
