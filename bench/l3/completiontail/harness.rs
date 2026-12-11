#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, BufWriter, Read, Write};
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

fn decode(input: &str) -> String {
    let bytes = input.as_bytes();
    assert_eq!(bytes.len() % 2, 0);
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let nibble = |byte| match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            _ => panic!("invalid hex digit"),
        };
        decoded.push(nibble(pair[0]) * 16 + nibble(pair[1]));
    }
    String::from_utf8(decoded).expect("host input must be valid UTF-8")
}

fn compare() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for input in io::stdin().lock().lines() {
        let text = decode(&input?);
        writeln!(
            output,
            "{}\t{}\t{}\t{}",
            u8::from(hand::completion_tail(&text)),
            hand::line_breaks(&text),
            u8::from(pruv::completion_tail(&text)),
            pruv::line_breaks(&text),
        )?;
    }
    output.flush()
}

fn measure<T>(text: &str, calls: usize, scan: impl Fn(&str) -> T) {
    for _ in 0..128 {
        black_box(scan(black_box(text)));
    }
    let start = Instant::now();
    MEASURING.store(true, Relaxed);
    for _ in 0..calls {
        black_box(scan(black_box(text)));
    }
    MEASURING.store(false, Relaxed);
    let ns_per_call = start.elapsed().as_nanos() as f64 / calls as f64;
    println!("{ns_per_call:.6} {} {}", ALLOCATIONS.load(Relaxed), PEAK.load(Relaxed));
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    match args.as_slice() {
        [_] => compare(),
        [_, mode, lane, cell, calls] if mode == "bench" => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input)?;
            let text = decode(&input);
            let calls = calls.parse::<usize>().expect("call count");
            assert!(calls > 0);
            match (lane.as_str(), cell.starts_with("tail-")) {
                ("hand", true) => measure(&text, calls, hand::completion_tail),
                ("hand", false) => measure(&text, calls, hand::line_breaks),
                ("pruv", true) => measure(&text, calls, pruv::completion_tail),
                ("pruv", false) => measure(&text, calls, pruv::line_breaks),
                _ => panic!("unknown measurement lane {lane}"),
            }
            Ok(())
        }
        _ => panic!("usage: runner [bench LANE CELL CALLS]"),
    }
}
