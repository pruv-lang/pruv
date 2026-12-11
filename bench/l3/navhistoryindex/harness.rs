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
    let resolve: fn(i64, i64) -> i64 = match args[2].as_str() {
        "hand" => hand::history_index,
        "gen" => generated::history_index,
        _ => panic!("unknown lane"),
    };

    match args[1].as_str() {
        "cases" => {
            for row in io::stdin().lock().lines() {
                let row = row.unwrap();
                let (a, d) = row.split_once(' ').unwrap();
                println!("{}", resolve(a.parse().unwrap(), d.parse().unwrap()));
            }
        }
        "bench" => {
            let rounds: usize = args[3].parse().unwrap();
            let pairs: Vec<_> = (0..4096i64).map(|i| ((i * 17 % 73) - 3, (i * 13 % 31) - 15)).collect();
            let pairs = black_box(pairs.as_slice());
            let base = LIVE.load(Relaxed);
            let allocs = ALLOCS.load(Relaxed);
            PEAK.store(base, Relaxed);
            let mut checksum = 0i64;
            let start = Instant::now();
            for _ in 0..rounds {
                for &(active, displacement) in pairs {
                    checksum = checksum.wrapping_add(black_box(resolve(black_box(active), black_box(displacement))));
                }
            }
            let ns = start.elapsed().as_nanos() as f64 / (rounds * pairs.len()) as f64;
            let allocated = ALLOCS.load(Relaxed) - allocs;
            let peak = PEAK.load(Relaxed) - base;
            println!("{ns:.6} {allocated} {peak} {}", black_box(checksum));
        }
        _ => panic!("usage: cases <hand|gen> or bench <hand|gen> <rounds>"),
    }
}
