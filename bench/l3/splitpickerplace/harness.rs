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

struct Fixture {
    disabled: bool,
    width: f64,
    height: f64,
    right: f64,
    picker_width: f64,
    inner_width: f64,
    bottom: f64,
}

#[inline(never)]
fn smoke(entry: impl Fn(&Fixture) -> u64) {
    let cases: Vec<_> = (0..32_768)
        .map(|i| Fixture {
            disabled: i % 11 == 0,
            width: f64::from(i % 53) / 4.0,
            height: f64::from(i % 87) / 4.0,
            right: f64::from((i * 37) % 4199) / 4.0,
            picker_width: f64::from(i % 299),
            inner_width: f64::from(i % 1129),
            bottom: f64::from(i % 719) / 8.0,
        })
        .collect();
    let baseline = LIVE.load(Relaxed);
    ALLOCS.store(0, Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    let mut sum = 0u64;
    for _ in 0..128 {
        for fixture in black_box(&cases) {
            sum = sum.wrapping_add(black_box(entry(black_box(fixture))));
        }
    }
    let elapsed = start.elapsed().as_nanos();
    println!("{elapsed} {} {} {sum}", ALLOCS.load(Relaxed), PEAK.load(Relaxed) - baseline);
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--smoke") {
        match args.next().as_deref() {
            Some("invalid_anchor") => smoke(|f| kernel::invalid_anchor(f.disabled, f.width, f.height) as u64),
            Some("picker_left") => smoke(|f| kernel::picker_left(f.right, f.picker_width, f.inner_width).to_bits()),
            Some("picker_top") => smoke(|f| kernel::picker_top(f.bottom).to_bits()),
            _ => panic!("unknown smoke entry"),
        }
        return Ok(());
    }
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_whitespace();
        let disabled = fields.next().unwrap() == "1";
        let mut read = || f64::from_bits(u64::from_str_radix(fields.next().unwrap(), 16).unwrap());
        let fixture = Fixture {
            disabled, width: read(), height: read(), right: read(),
            picker_width: read(), inner_width: read(), bottom: read(),
        };
        let invalid = kernel::invalid_anchor(fixture.disabled, fixture.width, fixture.height);
        let left = kernel::picker_left(fixture.right, fixture.picker_width, fixture.inner_width);
        let top = kernel::picker_top(fixture.bottom);
        writeln!(stdout, "{} {:016x} {:016x}", u8::from(invalid), left.to_bits(), top.to_bits())?;
    }
    stdout.flush()
}
