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
    flags: Vec<bool>,
    start: usize,
    end: usize,
}

fn read_input(line: &str) -> Input {
    let mut fields = line.splitn(3, '\t');
    let start = fields.next().unwrap().parse().unwrap();
    let end = fields.next().unwrap().parse().unwrap();
    let flags = fields.next().unwrap().bytes().map(|flag| match flag {
        b'0' => false,
        b'1' => true,
        _ => panic!("invalid speech flag"),
    }).collect();
    Input { flags, start, end }
}

fn compare(cases: &[Input], call: impl Fn(&[bool], usize, usize) -> usize) {
    for input in cases {
        println!("{}", call(&input.flags, input.start, input.end));
    }
}

fn measure(cases: &[Input], calls: usize, call: impl Fn(&[bool], usize, usize) -> usize) {
    let repetitions = calls / cases.len();
    ENABLED.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..repetitions {
        for input in cases {
            let input = black_box(input);
            black_box(call(&input.flags, input.start, input.end));
        }
    }
    let elapsed = start.elapsed();
    ENABLED.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0);
    let count = cases.len() * repetitions;
    println!("{} {} {}", elapsed.as_nanos() as f64 / count as f64,
             ALLOCS.load(Relaxed), PEAK.load(Relaxed));
}

fn main() {
    let cases: Vec<Input> = io::stdin().lock().lines()
        .map(|line| read_input(&line.unwrap())).collect();
    match std::env::args().nth(1).as_deref() {
        Some("hand") => compare(&cases, hand::speech_in),
        Some("port") => compare(&cases, port::speech_in),
        Some("time-hand-short") => measure(&cases, 24_000_000, hand::speech_in),
        Some("time-port-short") => measure(&cases, 24_000_000, port::speech_in),
        Some("time-hand-long") => measure(&cases, 160_000, hand::speech_in),
        Some("time-port-long") => measure(&cases, 160_000, port::speech_in),
        _ => panic!("expected a lane and, for timing, a window group"),
    }
}
