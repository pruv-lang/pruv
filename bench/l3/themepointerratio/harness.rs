use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, Read};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

#[cfg(not(generated))]
#[path = "hand/pointer.rs"]
mod implementation;
#[cfg(generated)]
mod implementation {
    include!(env!("PIECE_BINDING"));
}

// Keep the optimized leaf available for disassembly and use that same entry in smoke.
#[inline(never)]
#[no_mangle]
pub extern "C" fn pointer_leaf(value: f64, extent: f64) -> f64 {
    implementation::pointer_ratio(value, extent)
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
    // Rust clamp alone preserves the sign that the pinned JS removes.
    assert_eq!((-0.0_f64).clamp(0.0, 1.0).to_bits(), (-0.0_f64).to_bits());
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let cases: Vec<(f64, f64)> = input
        .lines()
        .map(|line| {
            let (value, extent) = line.split_once(' ').unwrap();
            let decode = |word| f64::from_bits(u64::from_str_radix(word, 16).unwrap());
            (decode(value), decode(extent))
        })
        .collect();
    drop(input);

    if let Some(repetitions) = std::env::args().nth(1) {
        let repetitions: usize = repetitions.parse().unwrap();
        let baseline = LIVE.load(Relaxed);
        PEAK.store(baseline, Relaxed);
        let allocs_before = ALLOCS.load(Relaxed);
        let start = Instant::now();
        let mut sum = 0_u64;
        for _ in 0..repetitions {
            for &(value, extent) in black_box(cases.as_slice()) {
                sum = sum.wrapping_add(black_box(pointer_leaf(value, extent).to_bits()));
            }
        }
        let nanos = start.elapsed().as_nanos();
        let allocs = ALLOCS.load(Relaxed) - allocs_before;
        let peak = PEAK.load(Relaxed);
        println!("{nanos} {allocs} {peak} {} {sum}", peak - baseline);
    } else {
        for (value, extent) in cases {
            println!("{:016x}", pointer_leaf(value, extent).to_bits());
        }
    }
}
