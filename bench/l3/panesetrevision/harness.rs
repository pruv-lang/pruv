use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, Read};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

#[cfg(not(generated))]
#[path = "hand/revision.rs"]
mod implementation;
#[cfg(generated)]
mod implementation {
    include!(env!("PIECE_BINDING"));
}

// Keep the optimized leaf available for disassembly and use that same entry in smoke.
#[inline(never)]
#[no_mangle]
pub extern "C" fn revision_leaf(prior: i64, sample: i64) -> i64 {
    implementation::advance_revision(prior, sample)
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let size = layout.size();
            PEAK.fetch_max(LIVE.fetch_add(size, Relaxed) + size, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let cases: Vec<(i64, i64)> = input
        .lines()
        .map(|line| {
            let (prior, sample) = line.split_once(' ').unwrap();
            (prior.parse().unwrap(), sample.parse().unwrap())
        })
        .collect();
    drop(input);

    if let Some(repetitions) = std::env::args().nth(1) {
        let repetitions: usize = repetitions.parse().unwrap();
        let baseline = LIVE.load(Relaxed);
        PEAK.store(baseline, Relaxed);
        let allocs_before = ALLOCS.load(Relaxed);
        let start = Instant::now();
        let mut sum = 0_i64;
        for _ in 0..repetitions {
            for &(prior, sample) in black_box(cases.as_slice()) {
                sum = sum.wrapping_add(black_box(revision_leaf(prior, sample)));
            }
        }
        let nanos = start.elapsed().as_nanos();
        let allocs = ALLOCS.load(Relaxed) - allocs_before;
        let peak = PEAK.load(Relaxed);
        println!("{nanos} {allocs} {peak} {} {sum}", peak - baseline);
    } else {
        for (prior, sample) in cases {
            println!("{}", revision_leaf(prior, sample));
        }
    }
}
