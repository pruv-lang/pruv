#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, BufWriter, Read, Write};
use std::ops::Deref;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;

#[global_allocator]
static ALLOCATOR: Meter = Meter;

static MEASURING: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn record_allocation(size: usize) {
    ALLOCATIONS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if MEASURING.load(Relaxed) && !ptr.is_null() {
            record_allocation(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc_zeroed(layout);
        if MEASURING.load(Relaxed) && !ptr.is_null() {
            record_allocation(layout.size());
        }
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, layout, size);
        if MEASURING.load(Relaxed) && !ptr.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            record_allocation(size);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if MEASURING.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        System.dealloc(ptr, layout);
    }
}

fn decode(line: &str) -> Vec<i64> {
    line.split_ascii_whitespace()
        .map(|field| {
            let page = field.parse::<i64>().expect("page as a decimal integer");
            assert!((1..=9_007_199_254_740_991).contains(&page));
            page
        })
        .collect()
}

fn compare() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for input in io::stdin().lock().lines() {
        let pages = decode(&input?);
        let hand = hand::range_text(&pages);
        let pruv = pruv::range_text(&pages);
        writeln!(output, "{}\t{}", hand.as_str(), pruv.as_str())?;
    }
    output.flush()
}

fn measure<T: Deref<Target = str>>(pages: &[i64], calls: usize, range_text: impl Fn(&[i64]) -> T) {
    for _ in 0..128 {
        black_box(range_text(black_box(pages)));
    }
    let mut checksum = 0u64;
    MEASURING.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..calls {
        let out = range_text(black_box(pages));
        checksum = checksum.wrapping_add(out.bytes().map(u64::from).sum::<u64>());
    }
    let elapsed = start.elapsed();
    MEASURING.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0, "retained output allocation");
    let ns = elapsed.as_nanos() as f64 / calls as f64;
    println!("{ns:.6} {} {} {checksum}", ALLOCATIONS.load(Relaxed), PEAK.load(Relaxed));
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_] => compare(),
        [_, mode, lane, calls] if mode == "bench" => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input)?;
            let pages = decode(&input);
            let calls: usize = calls.parse().expect("positive call count");
            assert!(calls > 0);
            match lane.as_str() {
                "hand" => measure(&pages, calls, hand::range_text),
                "pruv" => measure(&pages, calls, pruv::range_text),
                _ => panic!("unknown lane {lane}"),
            }
            Ok(())
        }
        _ => panic!("usage: runner [bench hand|pruv CALLS]"),
    }
}
