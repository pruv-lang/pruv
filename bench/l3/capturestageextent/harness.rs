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
pub extern "C" fn evaluate(current: i64, required: i64) -> i64 {
    solution::extent(current, required)
}

fn main() -> io::Result<()> {
    let cases = io::stdin()
        .lock()
        .lines()
        .map(|line| {
            let line = line?;
            let (current, required) = line.split_once(' ').unwrap();
            Ok((current.parse::<i64>().unwrap(), required.parse::<i64>().unwrap()))
        })
        .collect::<io::Result<Vec<_>>>()?;
    if std::env::args().nth(1).as_deref() == Some("bench") {
        let repeats = 1_500;
        let mut digest = 0u64;
        TRACK.store(true, Relaxed);
        let start = Instant::now();
        for _ in 0..repeats {
            for &(current, required) in black_box(&cases) {
                digest = digest.wrapping_add(black_box(evaluate(current, required)) as u64);
            }
        }
        let nanoseconds = start.elapsed().as_nanos() as f64 / (repeats * cases.len()) as f64;
        TRACK.store(false, Relaxed);
        println!("{nanoseconds} {} {} {digest}", ALLOCATIONS.load(Relaxed), PEAK.load(Relaxed));
    } else {
        let mut out = io::BufWriter::new(io::stdout().lock());
        for (current, required) in cases {
            writeln!(out, "{}", evaluate(current, required))?;
        }
        out.flush()?;
    }
    Ok(())
}
