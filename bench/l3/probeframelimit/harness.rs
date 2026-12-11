#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod generated;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let resolve: fn(usize) -> usize = match args[2].as_str() {
        "hand" => hand::frame_limit,
        "gen" => generated::frame_limit,
        _ => panic!("unknown lane"),
    };

    match args[1].as_str() {
        "cases" => {
            for row in io::stdin().lock().lines() {
                println!("{}", resolve(row.unwrap().parse().unwrap()));
            }
        }
        "bench" => {
            let rounds: usize = args[3].parse().unwrap();
            let counts: Vec<_> = (0..4096usize).map(|i| i * 17 % 43).collect();
            let counts = black_box(counts.as_slice());
            let base = LIVE.load(Relaxed);
            let allocs = ALLOCS.load(Relaxed);
            PEAK.store(base, Relaxed);
            let mut checksum = 0usize;
            let start = Instant::now();
            for _ in 0..rounds {
                for &count in counts {
                    checksum = checksum.wrapping_add(black_box(resolve(black_box(count))));
                }
            }
            let ns = start.elapsed().as_nanos() as f64 / (rounds * counts.len()) as f64;
            let allocated = ALLOCS.load(Relaxed) - allocs;
            let peak = PEAK.load(Relaxed) - base;
            println!("{ns:.6} {allocated} {peak} {}", black_box(checksum));
        }
        _ => panic!("usage: cases <hand|gen> or bench <hand|gen> <rounds>"),
    }
}
