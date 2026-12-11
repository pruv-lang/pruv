#[allow(dead_code)]
#[path = "@MODULE@"]
mod kernel;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

#[inline(never)]
fn measure(mut kernel: impl FnMut(f64, f64) -> u64, cases: &[(f64, f64)]) {
    let baseline = LIVE.load(Relaxed);
    ALLOCS.store(0, Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    let mut sum = 0u64;
    for _ in 0..128 {
        for &(a, b) in black_box(cases) {
            sum = sum.wrapping_add(black_box(kernel(black_box(a), black_box(b))));
        }
    }
    let elapsed = start.elapsed().as_nanos();
    let allocs = ALLOCS.load(Relaxed);
    let peak = PEAK.load(Relaxed) - baseline;
    println!("{elapsed} {allocs} {peak} {sum}");
}

fn smoke(entry: &str) {
    let cases: Vec<_> = (0..32_768)
        .map(|i| (f64::from(i % 4099) * 1.25, f64::from((i * 37) % 2897) * 0.125))
        .collect();
    match entry {
        "elapsed_seconds" => measure(|a, b| kernel::elapsed_seconds(a, b).to_bits(), &cases),
        "remaining_visible_ms" => measure(|a, b| kernel::remaining_visible_ms(a, b).to_bits(), &cases),
        _ => panic!("unexpected smoke entry: {entry}"),
    }
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--smoke") {
        smoke(&args.next().expect("smoke entry name"));
        return Ok(());
    }
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_whitespace();
        let op = fields.next().unwrap();
        let mut read = || f64::from_bits(u64::from_str_radix(fields.next().unwrap(), 16).unwrap());
        let (a, b) = (read(), read());
        match op {
            "elapsed" => writeln!(stdout, "{:016x}", kernel::elapsed_seconds(a, b).to_bits())?,
            "remaining" => writeln!(stdout, "{:016x}", kernel::remaining_visible_ms(a, b).to_bits())?,
            _ => panic!("unexpected operation: {op}"),
        }
    }
    stdout.flush()
}
