#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct CountingAllocator;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn record(size: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    PEAK.fetch_max(LIVE.fetch_add(size, Relaxed) + size, Relaxed);
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            record(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            LIVE.fetch_sub(old.size(), Relaxed);
            record(size);
        }
        ptr
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

fn cases() -> impl Iterator<Item = io::Result<(Vec<u8>, usize, usize)>> {
    io::stdin().lock().lines().map(|line| {
        let line = line?;
        let mut fields = line.split_ascii_whitespace();
        let offset = fields.next().unwrap().parse().unwrap();
        let length = fields.next().unwrap().parse().unwrap();
        let hex = fields.next().unwrap();
        let carrier = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        Ok((carrier, offset, length))
    })
}

fn render(shape: Option<(i64, i64)>) -> String {
    match shape {
        Some((width, height)) => format!("{width} {height}"),
        None => "-".into(),
    }
}

fn compare() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for case in cases() {
        let (carrier, offset, length) = case?;
        let bytes = &carrier[offset..offset + length];
        let hand = hand::encoded_size(bytes).map(|d| (d.width, d.height));
        let port = sol::encoded_size(bytes).map(|d| (d.width, d.height));
        writeln!(out, "{}\t{}", render(hand), render(port))?;
    }
    out.flush()
}

fn measure<T>(work: impl Fn(&[u8]) -> T, inputs: &[&[u8]], count: usize) {
    let allocs = ALLOCS.load(Relaxed);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    for _ in 0..count {
        for input in inputs {
            black_box(work(black_box(input)));
        }
    }
    let ns = start.elapsed().as_nanos();
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed) - baseline;
    println!("{ns} {allocs} {peak}");
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return compare();
    }
    let inputs = cases().collect::<io::Result<Vec<_>>>()?;
    let inputs: Vec<_> = inputs
        .iter()
        .map(|(carrier, offset, length)| &carrier[*offset..offset + length])
        .collect();
    let count = args[1].parse().unwrap();
    match args[0].as_str() {
        "hand" => measure(hand::encoded_size, &inputs, count),
        "port" => measure(sol::encoded_size, &inputs, count),
        _ => panic!("expected hand or port lane"),
    }
    Ok(())
}
