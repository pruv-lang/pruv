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
fn smoke() {
    let cases: Vec<_> = (0..32_768)
        .map(|i| {
            let deadline = if i % 2 == 0 { 10_000.0 } else { 15_000.0 };
            let started = f64::from(i % 2897) * 0.125;
            let now = started + f64::from((i * 37) % 160_001) * 0.1;
            (deadline, now, started)
        })
        .collect();
    let baseline = LIVE.load(Relaxed);
    ALLOCS.store(0, Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    let mut sum = 0u64;
    for _ in 0..128 {
        for &(until, now, started) in black_box(&cases) {
            let result = kernel::remaining_delay(black_box(until), black_box(now), black_box(started));
            sum = sum.wrapping_add(black_box(result.to_bits()));
        }
    }
    let elapsed = start.elapsed().as_nanos();
    println!("{elapsed} {} {} {sum}", ALLOCS.load(Relaxed), PEAK.load(Relaxed) - baseline);
}

fn main() -> io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--smoke") {
        smoke();
        return Ok(());
    }
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_whitespace();
        let mut read = || f64::from_bits(u64::from_str_radix(fields.next().unwrap(), 16).unwrap());
        let (until, now, started) = (read(), read(), read());
        writeln!(stdout, "{:016x}", kernel::remaining_delay(until, now, started).to_bits())?;
    }
    stdout.flush()
}
