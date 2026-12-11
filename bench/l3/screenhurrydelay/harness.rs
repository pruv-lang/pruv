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
fn smoke(delay: impl Fn(f64, f64) -> f64) {
    let cases: Vec<_> = (0..32_768)
        .map(|i| {
            let deadline = if i % 2 == 0 { 10_000.0 } else { 15_000.0 };
            let now = f64::from((i * 37) % 160_001) * 0.1;
            (deadline, now)
        })
        .collect();
    let baseline = LIVE.load(Relaxed);
    ALLOCS.store(0, Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    let mut sum = 0u64;
    for _ in 0..128 {
        for &(deadline, now) in black_box(&cases) {
            let result = delay(black_box(deadline), black_box(now));
            sum = sum.wrapping_add(black_box(result.to_bits()));
        }
    }
    let elapsed = start.elapsed().as_nanos();
    println!("{elapsed} {} {} {sum}", ALLOCS.load(Relaxed), PEAK.load(Relaxed) - baseline);
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--smoke") {
        match args.next().as_deref() {
            Some("timeout_delay") => smoke(kernel::timeout_delay),
            Some("hurry_delay") => smoke(kernel::hurry_delay),
            _ => panic!("unknown smoke entry"),
        }
        return Ok(());
    }
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_whitespace();
        let (deadline, now) = {
            let mut read = || f64::from_bits(u64::from_str_radix(fields.next().unwrap(), 16).unwrap());
            (read(), read())
        };
        writeln!(stdout, "{:016x} {:016x}", kernel::timeout_delay(deadline, now).to_bits(),
            kernel::hurry_delay(deadline, now).to_bits())?;
    }
    stdout.flush()
}
