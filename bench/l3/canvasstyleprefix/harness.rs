use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufWriter, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

mod solution;

struct MeasuredAllocator;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for MeasuredAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCATIONS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: MeasuredAllocator = MeasuredAllocator;

#[no_mangle]
pub fn inspect_scan_len(size: usize) -> usize {
    solution::scan_len(size)
}

fn main() -> io::Result<()> {
    let mode = std::env::args().nth(1);
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    let sizes: Vec<usize> = input.lines().map(|line| line.parse().unwrap()).collect();
    drop(input);
    if mode.as_deref() == Some("shape") {
        // Keep one linked scalar entry address for disassembly.
        let inspect = black_box(inspect_scan_len as fn(usize) -> usize);
        println!("{}", inspect(sizes[0]));
    } else if mode.as_deref() == Some("smoke") {
        let baseline = LIVE.load(Relaxed);
        let allocations_before = ALLOCATIONS.load(Relaxed);
        PEAK.store(baseline, Relaxed);
        let start = Instant::now();
        let mut checksum = 0usize;
        for _ in 0..2048 {
            for &size in black_box(&sizes) {
                checksum = checksum.wrapping_add(solution::scan_len(black_box(size)));
            }
        }
        let ns = start.elapsed().as_nanos();
        let allocations = ALLOCATIONS.load(Relaxed) - allocations_before;
        let heap = PEAK.load(Relaxed);
        println!("{ns} {} {allocations} {heap} {}", black_box(checksum), heap - baseline);
    } else {
        let mut out = BufWriter::new(io::stdout().lock());
        for size in sizes {
            writeln!(out, "{}", solution::scan_len(size))?;
        }
    }
    Ok(())
}
