#[path = "@MODULE@"]
mod solution;

use solution::{initial_take, retry_take};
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

fn read_cases(input: impl BufRead) -> io::Result<Vec<(usize, usize)>> {
    input.lines().map(|line| {
        let line = line?;
        let (length, take) = line.split_once(' ').unwrap();
        let take = take.parse().unwrap();
        assert!((1..=30).contains(&take));
        Ok((length.parse().unwrap(), take))
    }).collect()
}

fn main() -> io::Result<()> {
    let cases = read_cases(io::stdin().lock())?;
    if std::env::args().nth(1).as_deref() != Some("smoke") {
        let mut out = io::BufWriter::new(io::stdout().lock());
        for (length, take) in cases {
            writeln!(out, "{} {}", initial_take(length), retry_take(take))?;
        }
        return out.flush();
    }

    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    ALLOCATIONS.store(0, Relaxed);
    let began = Instant::now();
    let mut checksum = 0usize;
    for _ in 0..4096 {
        for &(length, take) in black_box(cases.as_slice()) {
            checksum = checksum.wrapping_add(initial_take(length)).wrapping_add(retry_take(take));
        }
    }
    let elapsed = began.elapsed().as_nanos();
    let allocations = ALLOCATIONS.load(Relaxed);
    let peak = PEAK.load(Relaxed);
    println!("{elapsed} {} {allocations} {peak} {}", black_box(checksum), peak - live);
    Ok(())
}
