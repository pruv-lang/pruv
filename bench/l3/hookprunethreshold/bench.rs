use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

#[cfg(not(generated))]
#[path = "hand/hookprunethreshold.rs"]
mod solution;
#[cfg(generated)]
mod solution {
    include!(env!("PIECE_BINDING"));
}

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

struct Counted;

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static HEAP: Counted = Counted;

#[no_mangle]
#[inline(never)]
pub extern "C" fn prune_threshold_leaf(live: usize) -> usize {
    solution::next_prune_at(live)
}

fn main() {
    let fixtures: Vec<usize> = io::stdin()
        .lock()
        .lines()
        .map(|line| line.unwrap().parse().unwrap())
        .collect();

    let baseline = LIVE.load(Relaxed);
    let prepared_peak = PEAK.swap(baseline, Relaxed);
    let allocations = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut checksum = 0usize;
    for _ in 0..1024 {
        for &live in &fixtures {
            checksum = checksum.wrapping_add(prune_threshold_leaf(black_box(live)));
        }
    }
    let ns = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - allocations;
    let peak = PEAK.load(Relaxed);
    println!("{ns} {allocations} {} {} {checksum}", peak.max(prepared_peak), peak - baseline);
}
