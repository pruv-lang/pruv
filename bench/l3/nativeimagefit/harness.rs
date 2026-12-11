#![allow(dead_code, unused_parens)]
#[cfg(hand_only)]
#[path = "hand/nativeimagefit.rs"]
mod implementation;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod implementation;

use implementation::observe;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static TRACK: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn grow(size: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(size as u64, Relaxed) + size as u64;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() && TRACK.load(Relaxed) { grow(layout.size()); }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if TRACK.load(Relaxed) { LIVE.fetch_sub(layout.size() as u64, Relaxed); }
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

fn sample(iterations: u64, mut call: impl FnMut() -> u64) {
    let mut checksum = 0u64;
    let start = Instant::now();
    for _ in 0..iterations {
        checksum = checksum.wrapping_add(call());
    }
    let elapsed = start.elapsed();
    TRACK.store(true, Relaxed);
    assert_eq!(black_box(call()).wrapping_mul(iterations), checksum);
    TRACK.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0);

    let rss = std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|status| status.lines().find_map(|line| {
            line.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse::<u64>().ok()
        }))
        .unwrap_or(0) * 1024;
    println!("{:.4} {} {} {} {}", elapsed.as_nanos() as f64 / iterations as f64,
             ALLOCS.load(Relaxed), PEAK.load(Relaxed), rss, checksum);
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    if let Some(cell) = args.next() {
        let (width, height, side) = match cell.as_str() {
            "keep-below" => (7.0, 8.0, 20.0),
            "keep-at-cap" => (4.0, 3.0, 4.0),
            "resize-half-tie" => (4.0, 3.0, 2.0),
            "resize-one-pixel" => (1.0, 100.0, 2.0),
            _ => panic!("unknown cell {cell}"),
        };
        sample(args.next().unwrap().parse().unwrap(), || {
            let row = black_box(observe(black_box(width), black_box(height), black_box(side)));
            row.width.to_bits() ^ row.height.to_bits() ^ row.resize_calls as u64
        });
        return Ok(());
    }

    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_ascii_whitespace();
        let [width, height, side] = std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
        assert!(fields.next().is_none());
        let row = observe(width, height, side);
        let quality = if row.best { "best" } else if row.resize_calls == 0 { "-" } else { "?" };
        writeln!(output, "{} {} {} {} {} {} {}", row.get_size_calls, row.resize_calls,
                 u8::from(row.returned_original), u8::from(row.returned_resize),
                 row.width, row.height, quality)?;
    }
    output.flush()
}
