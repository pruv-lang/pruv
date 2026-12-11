#![allow(dead_code, unused_parens)]
#[cfg(hand_only)]
#[path = "hand/capturecrop.rs"]
mod implementation;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod implementation;

use implementation::{observe, Observation};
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

fn evaluate([width, height, dpr, present, x, y, w, h, natural_width]: [f64; 9]) -> Observation {
    observe(width, height, dpr, present == 1.0, x, y, w, h, natural_width)
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    if let Some(cell) = args.next() {
        let input = match cell.as_str() {
            "invalid" => [0.0, 80.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 150.0],
            "full" => [100.0, 80.0, 1.25, 0.0, 0.0, 0.0, 0.0, 0.0, 125.0],
            "crop" => [100.0, 80.0, 2.0, 1.0, 4.0, 6.0, 10.0, 8.0, 150.0],
            "clamp-cap-fallback" => [100.0, 20_000.0, 3.0, 1.0, 101.0, -1.0, 22.0, 0.0, 0.0],
            _ => panic!("unknown cell {cell}"),
        };
        sample(args.next().unwrap().parse().unwrap(), || {
            let row = black_box(evaluate(black_box(input)));
            row.dst_w.to_bits() ^ row.src_h.to_bits() ^ u64::from(row.valid)
        });
        return Ok(());
    }

    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_ascii_whitespace();
        let input = std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
        assert!(fields.next().is_none());
        let row = evaluate(input);
        let tag = if row.valid { "draw" } else { "lair-capture-size" };
        write!(output, "{tag}")?;
        for field in [row.x, row.y, row.w, row.h, row.out_w, row.out_h,
                      row.src_x, row.src_y, row.src_w, row.src_h,
                      row.dst_x, row.dst_y, row.dst_w, row.dst_h] {
            write!(output, " {:016x}", field.to_bits())?;
        }
        writeln!(output)?;
    }
    output.flush()
}
