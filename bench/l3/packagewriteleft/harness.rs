#[path = "@MODULE@"]
mod solution;

use solution::write_left;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn track(size: usize) {
    ALLOCATIONS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = System.alloc(layout);
        if !pointer.is_null() {
            track(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(pointer, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn main() -> io::Result<()> {
    let cases: Vec<(usize, usize)> = io::stdin().lock().lines().map(|line| {
        let line = line.unwrap();
        let (read, written) = line.split_once(' ').unwrap();
        (read.parse().unwrap(), written.parse().unwrap())
    }).collect();
    if std::env::args().nth(1).as_deref() != Some("smoke") {
        let mut out = io::BufWriter::new(io::stdout().lock());
        for (read, written) in cases {
            writeln!(out, "{}", write_left(read, written))?;
        }
        return out.flush();
    }
    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    ALLOCATIONS.store(0, Relaxed);
    let began = Instant::now();
    let mut checksum = 0usize;
    for _ in 0..4096 {
        for &(read, written) in black_box(cases.as_slice()) {
            checksum = checksum.wrapping_add(write_left(read, written));
        }
    }
    let elapsed = began.elapsed().as_nanos();
    let allocations = ALLOCATIONS.load(Relaxed);
    let peak = PEAK.load(Relaxed);
    println!("{elapsed} {} {allocations} {peak} {}", black_box(checksum), peak - live);
    Ok(())
}
