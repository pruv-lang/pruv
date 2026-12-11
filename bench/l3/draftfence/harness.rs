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

struct Input {
    body: String,
    language: String,
}

fn decode(hex: &str) -> String {
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn read_input(line: &str) -> Input {
    let (body, language) = line.split_once('\t').expect("expected two hex fields");
    Input {
        body: decode(body),
        language: decode(language),
    }
}

fn port_fenced(body: &str, language: &str) -> String {
    let result = port::fenced(body, language);
    #[cfg(pruv_llvm)]
    let result = result.into_string();
    result
}

fn compare(cases: &[Input], call: impl Fn(&str, &str) -> String) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for input in cases {
        let output = call(&input.body, &input.language);
        let mut encoded = String::with_capacity(output.len() * 2);
        for byte in output.bytes() {
            encoded.push(HEX[usize::from(byte >> 4)] as char);
            encoded.push(HEX[usize::from(byte & 15)] as char);
        }
        println!("{encoded}");
    }
}

fn measure(cases: &[Input], call: impl Fn(&str, &str) -> String) {
    let bytes_per_pass: usize = cases.iter().map(|input| input.body.len().max(1)).sum();
    let repetitions = (128 * 1024 * 1024 / bytes_per_pass)
        .min(1_000_000 / cases.len())
        .max(1);
    ENABLED.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..repetitions {
        for input in cases {
            let output = call(black_box(&input.body), black_box(&input.language));
            drop(black_box(output));
        }
    }
    let elapsed = start.elapsed();
    ENABLED.store(false, Relaxed);
    let calls = cases.len() * repetitions;
    assert_eq!(LIVE.load(Relaxed), 0);
    println!(
        "{} {} {} {}",
        elapsed.as_nanos() as f64 / calls as f64,
        ALLOCS.load(Relaxed),
        PEAK.load(Relaxed),
        calls,
    );
}

fn main() {
    let cases: Vec<Input> = io::stdin()
        .lock()
        .lines()
        .map(|line| read_input(&line.unwrap()))
        .collect();
    match std::env::args().nth(1).as_deref() {
        Some("hand") => compare(&cases, hand::fenced),
        Some("port") => compare(&cases, port_fenced),
        Some("time-hand") => measure(&cases, hand::fenced),
        Some("time-port") => measure(&cases, port_fenced),
        _ => panic!("expected hand, port, time-hand or time-port"),
    }
}
