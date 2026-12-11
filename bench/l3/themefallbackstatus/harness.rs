#[path = "@LANE@"]
mod lane;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, BufWriter, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOCATIONS.fetch_add(1, Relaxed);
            let old = LIVE.fetch_add(layout.size(), Relaxed);
            PEAK.fetch_max(old + layout.size(), Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[inline(never)]
fn benchmark(statuses: &[u64], rounds: usize) {
    ALLOCATIONS.store(0, Relaxed);
    let base = LIVE.load(Relaxed);
    PEAK.store(base, Relaxed);

    let started = Instant::now();
    let mut discards = 0;
    for _ in 0..rounds {
        let mut batch_discards = 0;
        for &status in black_box(statuses) {
            batch_discards += usize::from(lane::discard_theme_fallback(status));
        }
        discards += black_box(batch_discards);
    }
    let elapsed_ns = started.elapsed().as_nanos();

    let allocations = ALLOCATIONS.load(Relaxed);
    let peak_extra = PEAK.load(Relaxed) - base;
    println!("{elapsed_ns} {allocations} {peak_extra} {discards}");
}

fn main() -> io::Result<()> {
    let rounds = std::env::args().nth(1).map(|arg| arg.parse().unwrap());
    let statuses: Vec<u64> = io::stdin()
        .lock()
        .lines()
        .map(|line| line.map(|line| line.parse().unwrap()))
        .collect::<io::Result<_>>()?;

    if let Some(rounds) = rounds {
        benchmark(&statuses, rounds);
    } else {
        let mut out = BufWriter::new(io::stdout().lock());
        for status in statuses {
            writeln!(out, "{}", u8::from(lane::discard_theme_fallback(status)))?;
        }
        out.flush()?;
    }
    Ok(())
}
