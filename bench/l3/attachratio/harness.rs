#![allow(dead_code)]

#[path = "hand.rs"]
mod hand;
#[path = "solution.rs"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, BufWriter, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;

#[global_allocator]
static ALLOCATOR: Meter = Meter;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK_BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOCATIONS.fetch_add(1, Relaxed);
            let live = LIVE_BYTES.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK_BYTES.fetch_max(live, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE_BYTES.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

type Case = (i64, i64, bool);

fn cases() -> Vec<Case> {
    io::stdin()
        .lock()
        .lines()
        .map(|line| {
            let line = line.unwrap();
            let mut fields = line.split_whitespace();
            let size = fields.next().unwrap().parse().unwrap();
            let sent = fields.next().unwrap().parse().unwrap();
            let done = fields.next().unwrap().parse().unwrap();
            assert!(fields.next().is_none());
            (size, sent, done)
        })
        .collect()
}

fn judge(cases: &[Case]) -> io::Result<()> {
    let mut stdout = BufWriter::new(io::stdout().lock());
    for &(size, sent, done) in cases {
        let hand = hand::upload_ratio(size, sent, done).to_bits();
        let port = solution::upload_ratio(size, sent, done).to_bits();
        writeln!(stdout, "{hand:016x} {port:016x}")?;
    }
    stdout.flush()
}

fn smoke(cases: &[Case], repeat: usize, ratio: impl Fn(i64, i64, bool) -> f64) {
    let allocations_before = ALLOCATIONS.load(Relaxed);
    let live_before = LIVE_BYTES.load(Relaxed);
    PEAK_BYTES.store(live_before, Relaxed);
    let mut checksum = 0_u64;
    let start = Instant::now();
    for _ in 0..repeat {
        for &case in cases {
            let (size, sent, done) = black_box(case);
            checksum = checksum.wrapping_add(black_box(ratio(size, sent, done)).to_bits());
        }
    }
    let time = start.elapsed();
    let allocations = ALLOCATIONS.load(Relaxed) - allocations_before;
    let peak = PEAK_BYTES.load(Relaxed);
    let ns_per_call = time.as_secs_f64() * 1e9 / (cases.len() * repeat) as f64;
    println!(
        "{ns_per_call:.6} {allocations} {peak} {} {checksum:016x}",
        peak - live_before
    );
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let cases = cases();
    match args.as_slice() {
        [] => judge(&cases),
        [lane, repeat] => {
            let repeat = repeat.parse().unwrap();
            assert!(!cases.is_empty() && repeat > 0);
            match lane.as_str() {
                "hand" => smoke(&cases, repeat, hand::upload_ratio),
                "pruv" => smoke(&cases, repeat, solution::upload_ratio),
                _ => panic!("unknown lane {lane}"),
            }
            Ok(())
        }
        _ => panic!("expected no arguments or a lane and repetition count"),
    }
}
