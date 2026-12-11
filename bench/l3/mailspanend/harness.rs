#[path = "@MODULE@"]
mod solution;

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

#[no_mangle]
#[inline(never)]
pub extern "C" fn evaluate(start: usize, fragment_units: usize) -> usize {
    solution::span_end(start, fragment_units)
}

fn main() -> io::Result<()> {
    let cases = io::stdin()
        .lock()
        .lines()
        .map(|line| {
            let line = line?;
            let (start, fragment_units) = line.split_once(' ').unwrap();
            let (start, fragment_units) = (start.parse::<usize>().unwrap(), fragment_units.parse::<usize>().unwrap());
            assert!(start as u64 <= 9_007_199_254_740_991);
            assert!((fragment_units as u64) <= 9_007_199_254_740_991 - start as u64);
            assert!(start.checked_add(fragment_units).is_some());
            Ok((start, fragment_units))
        })
        .collect::<io::Result<Vec<_>>>()?;
    if std::env::args().nth(1).as_deref() == Some("bench") {
        let repeats = 1_500;
        let mut digest = 0u64;
        TRACK.store(true, Relaxed);
        let start = Instant::now();
        for _ in 0..repeats {
            for &(start, fragment_units) in black_box(&cases) {
                digest = digest.wrapping_add(black_box(evaluate(start, fragment_units)) as u64);
            }
        }
        let nanoseconds = start.elapsed().as_nanos() as f64 / (repeats * cases.len()) as f64;
        TRACK.store(false, Relaxed);
        println!("{nanoseconds} {} {} {digest}", ALLOCATIONS.load(Relaxed), PEAK.load(Relaxed));
    } else {
        let mut out = io::BufWriter::new(io::stdout().lock());
        for (start, fragment_units) in cases {
            writeln!(out, "{}", evaluate(start, fragment_units))?;
        }
        out.flush()?;
    }
    Ok(())
}
