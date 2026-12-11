#![allow(dead_code, unused_parens)]

#[path = "hand/srgbcontrast.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::io::{self, BufRead};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static TRACK: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn grow(bytes: usize) {
    ALLOCATIONS.fetch_add(1, Relaxed);
    let total = LIVE.fetch_add(bytes as u64, Relaxed) + bytes as u64;
    PEAK.fetch_max(total, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() && TRACK.load(Relaxed) {
            grow(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if TRACK.load(Relaxed) {
            LIVE.fetch_sub(layout.size() as u64, Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        if !ptr.is_null() && TRACK.load(Relaxed) {
            LIVE.fetch_sub(layout.size() as u64, Relaxed);
            grow(size);
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn sample(iterations: u64, mut evaluate: impl FnMut() -> f64) {
    let mut checksum = 0u64;
    let start = Instant::now();
    for _ in 0..iterations {
        checksum = checksum.wrapping_add(evaluate().to_bits());
    }
    let elapsed = start.elapsed();
    TRACK.store(true, Relaxed);
    let score = black_box(evaluate());
    TRACK.store(false, Relaxed);
    assert_eq!(score.to_bits().wrapping_mul(iterations), checksum);
    assert_eq!(LIVE.load(Relaxed), 0);
    // Linux wait4 can include the parent's high-water mark before exec.
    let rss = std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|status| status.lines().find_map(|line| {
            line.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse::<u64>().ok()
        }))
        .unwrap_or(0) * 1024;
    println!("{:.4} {} {} {} {}", elapsed.as_nanos() as f64 / iterations as f64,
             ALLOCATIONS.load(Relaxed), PEAK.load(Relaxed), rss, score);
}

macro_rules! dispatch {
    ($port:ident, $args:ident) => {{
        if let Some(cell) = $args.get(2) {
            let iterations = $args[3].parse().unwrap();
            let (hex, dark) = match cell.as_str() {
                "dark-near" => ("#ff55cf", true),
                "light-near" => ("#9900b8", false),
                "dark-knee" => ("#0a0b0c", true),
                "light-knee" => ("#0a0b0c", false),
                _ => panic!("unknown cell {cell}"),
            };
            sample(iterations, || {
                black_box($port::weakest(black_box(hex), black_box(dark)))
            });
        } else {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                let args: Vec<_> = line.split_ascii_whitespace().collect();
                let score = match args.as_slice() {
                    ["score", hex, dark] => {
                        let score = $port::weakest(hex, *dark == "1");
                        println!("{score:.17e} {}", u8::from(score >= 4.6));
                        continue;
                    }
                    ["rgb", hex, channel] => $port::judge_rgb(hex, channel.parse().unwrap()),
                    ["linear", channel] => $port::to_linear(channel.parse().unwrap()),
                    ["luminance", r, g, b] => {
                        $port::judge_luminance(r.parse().unwrap(), g.parse().unwrap(), b.parse().unwrap())
                    }
                    ["ratio", a, b] => $port::judge_ratio(a, b),
                    ["mix", front, amount, base, channel] => {
                        $port::judge_mix(front, amount.parse().unwrap(), base, channel.parse().unwrap())
                    }
                    _ => panic!("unknown case: {line}"),
                };
                println!("{score:.17e}");
            }
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" => dispatch!(hand, args),
        #[cfg(not(hand_only))]
        "pruv" => dispatch!(solution, args),
        lane => panic!("unknown lane {lane}"),
    }
}
