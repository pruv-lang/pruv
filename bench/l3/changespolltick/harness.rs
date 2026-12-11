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
fn smoke<T>(cases: Vec<T>, decide: impl Fn(&T) -> u64) {
    let baseline = LIVE.load(Relaxed);
    ALLOCS.store(0, Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    let mut sum = 0u64;
    for _ in 0..128 {
        for input in black_box(&cases) {
            sum = sum.wrapping_add(black_box(decide(black_box(input))));
        }
    }
    let elapsed = start.elapsed().as_nanos();
    println!("{elapsed} {} {} {sum}", ALLOCS.load(Relaxed), PEAK.load(Relaxed) - baseline);
}

fn from_hex(word: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(word, 16).unwrap())
}

fn bits(value: f64) -> u64 {
    if value.is_nan() { f64::NAN.to_bits() } else { value.to_bits() }
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--smoke") {
        match args.next().as_deref() {
            Some("poll_left") => smoke((0..32_768).map(|i| {
                let until = 1000.0 + f64::from(i % 127);
                let sample = until - f64::from(i % 523 - 100) / 4.0;
                (until, sample)
            }).collect(), |&(until, sample)| kernel::poll_left(until, sample).to_bits()),
            Some("poll_expired") => smoke((0..32_768).map(|i|
                f64::from(i % 523 - 100) / 4.0).collect(),
                |&left| u64::from(kernel::poll_expired(left))),
            Some("poll_delay") => smoke((0..32_768).map(|i|
                f64::from(i % 523 - 100) / 4.0).collect(),
                |&left| kernel::poll_delay(left).to_bits()),
            _ => panic!("unknown smoke entry"),
        }
        return Ok(());
    }
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_whitespace();
        let until = from_hex(fields.next().unwrap());
        let sample = from_hex(fields.next().unwrap());
        let left = kernel::poll_left(until, sample);
        writeln!(stdout, "{:016x} {} {:016x}", bits(left),
            u8::from(kernel::poll_expired(left)), bits(kernel::poll_delay(left)))?;
    }
    stdout.flush()
}
