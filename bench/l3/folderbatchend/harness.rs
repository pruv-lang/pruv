#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod port;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static MEASURING: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if MEASURING.load(Relaxed) && !ptr.is_null() {
            ALLOCATIONS.fetch_add(1, Relaxed);
            PEAK.fetch_max(LIVE.fetch_add(layout.size(), Relaxed) + layout.size(), Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if MEASURING.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn run(inputs: &[usize], next_batch: impl Fn(usize) -> usize, timing: bool) {
    if !timing {
        for &index in inputs {
            println!("{}", next_batch(index));
        }
        return;
    }
    let repetitions = 20_000_000 / inputs.len();
    assert!(repetitions > 0);
    MEASURING.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..repetitions {
        for &index in black_box(inputs) {
            black_box(next_batch(index));
        }
    }
    let elapsed = start.elapsed();
    MEASURING.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0);
    println!(
        "{} {} {}",
        elapsed.as_nanos() as f64 / (repetitions * inputs.len()) as f64,
        ALLOCATIONS.load(Relaxed),
        PEAK.load(Relaxed)
    );
}

fn main() {
    let inputs: Vec<_> = io::stdin().lock().lines()
        .map(|line| line.unwrap().parse::<usize>().unwrap())
        .collect();
    match std::env::args().nth(1).as_deref() {
        Some("hand") => run(&inputs, hand::next_batch, false),
        Some("port") => run(&inputs, port::next_batch, false),
        Some("time-hand") => run(&inputs, hand::next_batch, true),
        Some("time-port") => run(&inputs, port::next_batch, true),
        _ => panic!("expected hand, port, time-hand, or time-port"),
    }
}
