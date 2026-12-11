mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            ALLOCATIONS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(pointer, layout) };
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn parse(line: &str) -> (usize, usize) {
    let (previous, incoming) = line.split_once(' ').unwrap();
    (previous.parse().unwrap(), incoming.parse().unwrap())
}

fn smoke(lines: impl BufRead) -> io::Result<()> {
    let fixtures: Vec<_> = lines.lines().map(|line| line.map(|line| parse(&line)))
        .collect::<io::Result<_>>()?;
    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    ALLOCATIONS.store(0, Relaxed);
    let began = Instant::now();
    let mut checksum = 0u64;
    for _ in 0..4096 {
        for &(previous, incoming) in black_box(fixtures.as_slice()) {
            checksum = checksum.wrapping_add(solution::latest(previous, incoming) as u64);
        }
    }
    let elapsed = began.elapsed().as_nanos();
    let allocations = ALLOCATIONS.load(Relaxed);
    let peak = PEAK.load(Relaxed);
    println!("{elapsed} {} {allocations} {peak} {}", black_box(checksum), peak - live);
    Ok(())
}

fn main() -> io::Result<()> {
    let lines = io::stdin().lock();
    if std::env::args().nth(1).as_deref() == Some("smoke") {
        return smoke(lines);
    }
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in lines.lines() {
        let (previous, incoming) = parse(&line?);
        writeln!(output, "{}", solution::latest(previous, incoming))?;
    }
    output.flush()
}
