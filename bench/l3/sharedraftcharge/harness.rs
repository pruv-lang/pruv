#[path = "@MODULE@"]
mod core;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufWriter, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
#[global_allocator]
static ALLOCATOR: Meter = Meter;
static METERING: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if METERING.load(Relaxed) && !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if METERING.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        System.dealloc(ptr, layout);
    }
}

fn main() -> io::Result<()> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    let pairs: Vec<(usize, usize)> = input
        .lines()
        .map(|line| {
            let (left, right) = line.split_once(' ').unwrap();
            let left: usize = left.parse().unwrap();
            let right: usize = right.parse().unwrap();
            assert!(left.checked_add(right).is_some());
            (left, right)
        })
        .collect();

    if let Some(repeats) = std::env::args().nth(1) {
        let repeats: usize = repeats.parse().unwrap();
        let mut checksum = 0usize;
        METERING.store(true, Relaxed);
        let start = Instant::now();
        for _ in 0..repeats {
            for &pair in &pairs {
                let (left, right) = black_box(pair);
                checksum = checksum.wrapping_add(black_box(core::add_bytes(left, right)));
            }
        }
        let elapsed = start.elapsed();
        METERING.store(false, Relaxed);
        println!(
            "{} {} {} {}",
            elapsed.as_nanos(),
            ALLOCS.load(Relaxed),
            PEAK.load(Relaxed),
            checksum,
        );
    } else {
        let mut out = BufWriter::new(io::stdout().lock());
        for (left, right) in pairs {
            writeln!(out, "{}", core::add_bytes(left, right))?;
        }
        out.flush()?;
    }
    Ok(())
}
