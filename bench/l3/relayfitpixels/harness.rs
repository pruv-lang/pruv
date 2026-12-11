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

fn fit_frame(width: f64, height: f64, source_width: f64, source_height: f64) -> (f64, f64, f64) {
    let scale = kernel::fit_scale(width, height, source_width, source_height);
    (scale, kernel::fit_extent(source_width, scale), kernel::fit_extent(source_height, scale))
}

#[inline(never)]
fn smoke() {
    let cases: Vec<_> = (0..32_768)
        .map(|i| {
            (
                f64::from(i % 1921 + 1),
                f64::from((i * 17) % 1081 + 1),
                f64::from((i * 37) % 3841 + 1),
                f64::from((i * 73) % 2161 + 1),
            )
        })
        .collect();
    let baseline = LIVE.load(Relaxed);
    ALLOCS.store(0, Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    let mut sum = 0u64;
    for _ in 0..128 {
        for &input in black_box(&cases) {
            let (w, h, sw, sh) = black_box(input);
            let (scale, width, height) = black_box(fit_frame(w, h, sw, sh));
            sum = sum.wrapping_add(scale.to_bits());
            sum = sum.wrapping_add(width.to_bits());
            sum = sum.wrapping_add(height.to_bits());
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
        let (scale, width, height) = fit_frame(read(), read(), read(), read());
        writeln!(stdout, "{:016x} {:016x} {:016x}", scale.to_bits(), width.to_bits(), height.to_bits())?;
    }
    stdout.flush()
}
