use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod compiled;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

struct Counting;

fn allocated(bytes: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    PEAK.fetch_max(LIVE.fetch_add(bytes, Relaxed) + bytes, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let result = unsafe { System.alloc(layout) };
        if !result.is_null() { allocated(layout.size()); }
        result
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let result = unsafe { System.alloc_zeroed(layout) };
        if !result.is_null() { allocated(layout.size()); }
        result
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let result = unsafe { System.realloc(ptr, layout, size) };
        if !result.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            allocated(size);
        }
        result
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(hex: &str) -> String {
    assert_eq!(hex.len() % 2, 0);
    String::from_utf8(
        (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect(),
    ).unwrap()
}

fn measure<I, O>(inputs: &[I], repeats: usize, call: impl Fn(&I) -> O) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    ALLOCS.store(0, Relaxed);
    let start = Instant::now();
    for _ in 0..repeats {
        for input in inputs {
            black_box(call(black_box(input)));
        }
    }
    let ns = start.elapsed().as_nanos();
    let allocs = ALLOCS.load(Relaxed);
    let peak = PEAK.load(Relaxed) - baseline;
    assert_eq!(LIVE.load(Relaxed), baseline);
    println!("{ns} {allocs} {peak}");
}

#[path = "hand/luidkey.rs"]
mod hand;

fn run(inputs: &[String], repeats: Option<usize>, call: impl Fn(&str) -> Option<String>) {
    if let Some(repeats) = repeats {
        measure(inputs, repeats, |text| call(text));
    } else {
        for text in inputs {
            println!("{}", call(text).as_deref().unwrap_or("-"));
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let repeats = args.next().map(|arg| arg.parse().unwrap());
    let inputs: Vec<_> = io::stdin().lock().lines().map(|line| decode(&line.unwrap())).collect();
    match lane.as_str() {
        "hand" => run(&inputs, repeats, hand::luid_key),
        #[cfg(not(hand_only))]
        "pruv" => run(&inputs, repeats, compiled::luid_key),
        _ => panic!("unknown lane {lane}"),
    }
}
