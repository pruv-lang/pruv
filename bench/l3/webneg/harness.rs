#[path = "hand/webneg.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn unhex(word: &str) -> String {
    if word == "-" { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    let data = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(data).unwrap()
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        let op = words.next().unwrap();
        let first = unhex(words.next().unwrap());
        match op {
            "C" => $lane::cache_control(&first, words.next().unwrap() == "1"),
            "X" => i64::from($lane::compressible_ext(&first)),
            "P" => $lane::pick_encoding(&first),
            "E" => i64::from($lane::etag_matches(&first, &unhex(words.next().unwrap()))),
            _ => panic!("unknown operation {op}"),
        }
    }};
}

fn measure(iterations: usize, mut call: impl FnMut() -> u64) {
    let mut checksum = 0u64;
    let allocations = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..iterations {
        checksum = checksum.wrapping_add(black_box(call()));
    }
    let elapsed = start.elapsed().as_nanos() as f64 / iterations as f64;
    let allocs = (ALLOCS.load(Ordering::Relaxed) - allocations) as f64 / iterations as f64;
    println!("{elapsed} {allocs} {checksum}");
}

macro_rules! perf {
    ($lane:ident, $cell:expr, $iterations:expr) => {{
        match $cell {
            "pick-typical-M" => {
                let header = "gzip, deflate, br, zstd";
                measure($iterations, || $lane::pick_encoding(black_box(header)) as u64);
            }
            "pick-long-M" => {
                let header = "gzip;q=0.701, X-test; ignored=4, BR; q=.70301, *;q=.1, ".repeat(64);
                measure($iterations, || $lane::pick_encoding(black_box(header.as_str())) as u64);
            }
            "etag-M" => {
                let mut header = "W/\"invalid\", \"stale\", W/\"obsolete\", ".repeat(16);
                header.push_str("W/\"target\", \"other\"");
                measure($iterations, || u64::from($lane::etag_matches(
                    black_box(header.as_str()), black_box("target"))));
            }
            _ => panic!("unknown performance cell"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let lane = args[1].as_str();
    if let Some(cell) = args.get(2) {
        let iterations = args[3].parse().unwrap();
        match lane {
            "hand" => perf!(hand, cell.as_str(), iterations),
            #[cfg(not(hand_only))]
            "pruv" => perf!(solution, cell.as_str(), iterations),
            _ => panic!("unknown lane {lane}"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let value = match lane {
            "hand" => case!(hand, line),
            #[cfg(not(hand_only))]
            "pruv" => case!(solution, line),
            _ => panic!("unknown lane {lane}"),
        };
        println!("{value}");
    }
}
