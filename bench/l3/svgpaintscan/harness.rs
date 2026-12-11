#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod port;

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

fn decode(input: &str) -> Vec<u8> {
    fn nibble(byte: u8) -> u8 {
        match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            _ => panic!("invalid hex digit"),
        }
    }

    assert_eq!(input.len() % 2, 0);
    input
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| nibble(pair[0]) << 4 | nibble(pair[1]))
        .collect()
}

fn compare() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let bitmap = decode(&line?);
        writeln!(
            output,
            "{} {}",
            u8::from(hand::painted(&bitmap)),
            u8::from(port::painted(&bitmap)),
        )?;
    }
    output.flush()
}

fn measure(bitmap: &[u8], calls: usize, painted: impl Fn(&[u8]) -> bool) {
    for _ in 0..128 {
        black_box(painted(black_box(bitmap)));
    }
    MEASURING.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..calls {
        black_box(painted(black_box(bitmap)));
    }
    let elapsed = start.elapsed();
    MEASURING.store(false, Relaxed);
    // Linux reports this process's high-water mark after exec, including fixture setup.
    let rss_kib = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status.lines().find_map(|line| {
                let value = line.strip_prefix("VmHWM:")?.split_whitespace().next()?;
                value.parse::<usize>().ok()
            })
        })
        .unwrap_or(0);
    println!(
        "{:.6} {} {} {}",
        elapsed.as_nanos() as f64 / calls as f64,
        ALLOCATIONS.load(Relaxed),
        PEAK.load(Relaxed),
        rss_kib,
    );
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [lane, calls] = args.as_slice() {
        let calls = calls.parse().expect("expected positive call count");
        let mut input = String::new();
        io::stdin().read_to_string(&mut input)?;
        let bitmap = decode(input.trim_end());
        match lane.as_str() {
            "hand" => measure(&bitmap, calls, hand::painted),
            "port" => measure(&bitmap, calls, port::painted),
            _ => panic!("expected hand or port lane"),
        }
        Ok(())
    } else {
        assert!(args.is_empty(), "expected no arguments or lane and call count");
        compare()
    }
}
