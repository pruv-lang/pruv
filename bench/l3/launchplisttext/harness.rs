#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod port;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ENABLED: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn added(bytes: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if ENABLED.load(Relaxed) && !ptr.is_null() {
            added(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc_zeroed(layout);
        if ENABLED.load(Relaxed) && !ptr.is_null() {
            added(layout.size());
        }
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let replacement = System.realloc(ptr, layout, new_size);
        if ENABLED.load(Relaxed) && !replacement.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            added(new_size);
        }
        replacement
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ENABLED.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(hex: &str) -> String {
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn port_transform(input: &str) -> String {
    let result = port::transform(input);
    #[cfg(pruv_llvm)]
    let result = result.into_string();
    result
}

fn compare(cases: &[String], call: impl Fn(&str) -> String) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for input in cases {
        let output = call(input);
        let mut encoded = String::with_capacity(output.len() * 2);
        for byte in output.bytes() {
            encoded.push(HEX[usize::from(byte >> 4)] as char);
            encoded.push(HEX[usize::from(byte & 15)] as char);
        }
        println!("{encoded}");
    }
}

fn measure(cases: &[String], call: impl Fn(&str) -> String) {
    let bytes_per_pass: usize = cases.iter().map(|input| input.len().max(1)).sum();
    let repetitions = (32 * 1024 * 1024 / bytes_per_pass)
        .min(1_000_000 / cases.len())
        .max(1);
    let mut checksum = 0u64;
    ENABLED.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..repetitions {
        for input in cases {
            let output = call(black_box(input));
            checksum = checksum.wrapping_add(consume(black_box(output.as_bytes())));
        }
    }
    let elapsed = start.elapsed();
    ENABLED.store(false, Relaxed);
    let calls = cases.len() * repetitions;
    assert_eq!(LIVE.load(Relaxed), 0);
    println!(
        "{} {} {} {} {}",
        elapsed.as_nanos() as f64 / calls as f64,
        ALLOCS.load(Relaxed),
        PEAK.load(Relaxed),
        calls,
        checksum,
    );
}

#[inline(never)]
fn consume(output: &[u8]) -> u64 {
    output.iter().map(|&byte| u64::from(byte)).sum()
}

fn main() {
    let cases: Vec<String> = io::stdin()
        .lock()
        .lines()
        .map(|line| decode(&line.unwrap()))
        .collect();
    match std::env::args().nth(1).as_deref() {
        Some("hand") => compare(&cases, hand::transform),
        Some("port") => compare(&cases, port_transform),
        Some("time-hand") => measure(&cases, hand::transform),
        Some("time-port") => measure(&cases, port_transform),
        _ => panic!("expected hand, port, time-hand or time-port"),
    }
}
