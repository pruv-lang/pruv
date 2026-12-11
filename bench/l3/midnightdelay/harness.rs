#[path = "@MODULE@"]
mod solution;

use solution::midnight_delay as evaluate;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct MeasuredAllocator;
static TRACK: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for MeasuredAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() && TRACK.load(Relaxed) {
            ALLOCATIONS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if TRACK.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        unsafe { System.dealloc(pointer, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: MeasuredAllocator = MeasuredAllocator;

fn main() -> io::Result<()> {
    let cases = io::stdin()
        .lock()
        .lines()
        .map(|line| {
            let line = line?;
            let mut fields = line.split_ascii_whitespace().map(|word| word.parse::<i64>().unwrap());
            let [now, midnight] = std::array::from_fn(|_| fields.next().unwrap());
            assert!(fields.next().is_none());
            let range = -8_640_000_000_000_000..=8_640_000_000_000_000;
            assert!(range.contains(&now) && range.contains(&midnight));
            Ok((now, midnight))
        })
        .collect::<io::Result<Vec<_>>>()?;
    if std::env::args().nth(1).as_deref() == Some("bench") {
        let repeats = 1_500;
        let mut digest = 0u64;
        TRACK.store(true, Relaxed);
        let start = Instant::now();
        for _ in 0..repeats {
            for &(now, midnight) in black_box(&cases) {
                digest = digest.wrapping_add(black_box(evaluate(now, midnight)) as u64);
            }
        }
        let nanoseconds = start.elapsed().as_nanos() as f64 / (repeats * cases.len()) as f64;
        TRACK.store(false, Relaxed);
        println!("{nanoseconds} {} {} {digest}", ALLOCATIONS.load(Relaxed), PEAK.load(Relaxed));
    } else {
        let mut out = io::BufWriter::new(io::stdout().lock());
        for (now, midnight) in cases {
            writeln!(out, "{}", evaluate(now, midnight))?;
        }
        out.flush()?;
    }
    Ok(())
}
