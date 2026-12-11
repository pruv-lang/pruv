#[path = "@MODULE@"]
mod solution;

use solution::advance_watermark;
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

fn read_cases(input: impl BufRead) -> io::Result<Vec<(i64, i64)>> {
    input.lines().map(|line| {
        let line = line?;
        let (previous, sequence) = line.split_once(' ').unwrap();
        let previous = previous.parse().unwrap();
        let sequence = sequence.parse().unwrap();
        assert!([previous, sequence].iter().all(|value| (-9_007_199_254_740_991..=9_007_199_254_740_991).contains(value)));
        Ok((previous, sequence))
    }).collect()
}

fn main() -> io::Result<()> {
    let cases = read_cases(io::stdin().lock())?;
    if std::env::args().nth(1).as_deref() != Some("smoke") {
        let mut out = io::BufWriter::new(io::stdout().lock());
        for (previous, sequence) in cases {
            writeln!(out, "{}", advance_watermark(previous, sequence))?;
        }
        return out.flush();
    }

    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    ALLOCATIONS.store(0, Relaxed);
    let began = Instant::now();
    let mut checksum = 0i64;
    for _ in 0..4096 {
        for &(previous, sequence) in black_box(cases.as_slice()) {
            checksum = checksum.wrapping_add(advance_watermark(previous, sequence));
        }
    }
    let elapsed = began.elapsed().as_nanos();
    let allocations = ALLOCATIONS.load(Relaxed);
    let peak = PEAK.load(Relaxed);
    println!("{elapsed} {} {allocations} {peak} {}", black_box(checksum), peak - live);
    Ok(())
}
