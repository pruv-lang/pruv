#![allow(dead_code, unused_parens)]

#[path = "hand/auxplacement.rs"]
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

fn sample(iterations: u64, mut evaluate: impl FnMut() -> u64) {
    let mut checksum = 0u64;
    let start = Instant::now();
    for _ in 0..iterations {
        checksum = checksum.wrapping_add(evaluate());
    }
    let elapsed = start.elapsed();
    TRACK.store(true, Relaxed);
    assert_eq!(black_box(evaluate()).wrapping_mul(iterations), checksum);
    TRACK.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0);
    // Linux wait4 can include the parent's high-water mark before exec.
    let rss = std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|status| status.lines().find_map(|line| {
            line.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse::<u64>().ok()
        }))
        .unwrap_or(0) * 1024;
    println!("{:.4} {} {} {} {}", elapsed.as_nanos() as f64 / iterations as f64,
             ALLOCATIONS.load(Relaxed), PEAK.load(Relaxed), rss, checksum);
}

fn components(text: &str) -> [i32; 4] {
    let mut fields = text.split(',');
    let result = std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
    assert!(fields.next().is_none());
    result
}

macro_rules! rect {
    ($port:ident, $components:expr) => {{
        let [x, y, width, height] = $components;
        $port::Rect { x, y, width, height }
    }};
}

macro_rules! dispatch {
    ($port:ident, $args:ident) => {{
        if let Some(cell) = $args.get(2) {
            let iterations = $args[3].parse().unwrap();
            let bounds = [-350, -200, 180, 201];
            let primary = [-400, -250, 301, 302];
            let away = [800, 500, 1280, 720];
            let displays = match cell.as_str() {
                "band-first" => vec![primary, away, away, away],
                "band-last" => vec![away, away, away, primary],
                "band-miss" => vec![away; 4],
                "band-empty" | "primary-center" | "primary-clamp" => vec![],
                _ => panic!("unknown cell {cell}"),
            };
            let areas: Vec<_> = displays.into_iter().map(|area| rect!($port, area)).collect();
            match cell.as_str() {
                "primary-center" | "primary-clamp" => {
                    let bounds = if cell == "primary-clamp" { [-350, -200, 500, 700] } else { bounds };
                    sample(iterations, || {
                        let placement = black_box($port::primary_fit(
                            rect!($port, black_box(bounds)), rect!($port, black_box(primary))));
                        (placement.x ^ placement.y ^ placement.width ^ placement.height) as u64
                    });
                }
                _ => sample(iterations, || {
                    u64::from(black_box($port::band_fits(rect!($port, black_box(bounds)), black_box(&areas))))
                }),
            }
        } else {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                let mut fields = line.split_ascii_whitespace();
                let op = fields.next().unwrap();
                let bounds = components(fields.next().unwrap());
                let primary = components(fields.next().unwrap());
                if op == "P" {
                    let row = $port::primary_fit(rect!($port, bounds), rect!($port, primary));
                    println!("P:{},{},{},{}", row.x, row.y, row.width, row.height);
                } else {
                    assert_eq!(op, "W");
                    let areas: Vec<_> = fields.map(|field| rect!($port, components(field))).collect();
                    let original = rect!($port, bounds);
                    let mut primary_calls = 0;
                    let fit = $port::band_fits(rect!($port, bounds), &areas);
                    let adjusted = if fit {
                        None
                    } else {
                        primary_calls += 1;
                        Some($port::primary_fit(rect!($port, bounds), rect!($port, primary)))
                    };
                    // Exactly the wrapper's host choice: either the original reference or a fresh value.
                    let (same, x, y, width, height) = match adjusted.as_ref() {
                        None => (true, i64::from(original.x), i64::from(original.y),
                                 i64::from(original.width), i64::from(original.height)),
                        Some(row) => (false, row.x, row.y, row.width, row.height),
                    };
                    println!("W:{}:{}:{primary_calls}:{x},{y},{width},{height}",
                             u8::from(fit), u8::from(same));
                }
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
