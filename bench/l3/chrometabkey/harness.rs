#![allow(dead_code)]

#[path = "hand/chrometabkey.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::io::{self, BufRead};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static TRACK: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn grow(bytes: usize) {
    ALLOCATIONS.fetch_add(1, Relaxed);
    let total = LIVE.fetch_add(bytes as u64, Relaxed) + bytes as u64;
    PEAK.fetch_max(total, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() && TRACK.load(Relaxed) {
            grow(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if TRACK.load(Relaxed) {
            LIVE.fetch_sub(layout.size() as u64, Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        if !ptr.is_null() && TRACK.load(Relaxed) {
            LIVE.fetch_sub(layout.size() as u64, Relaxed);
            grow(size);
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn sample(iterations: u64, mut evaluate: impl FnMut() -> u64) {
    let mut checksum = 0u64;
    let start = Instant::now();
    for _ in 0..iterations {
        checksum = checksum.wrapping_add(evaluate());
    }
    let elapsed = start.elapsed();
    TRACK.store(true, Relaxed);
    assert_eq!(black_box(evaluate()).wrapping_mul(iterations), checksum);
    TRACK.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0);
    // Linux wait4 can include the parent's high-water mark before exec.
    let rss = std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|status| status.lines().find_map(|line| {
            line.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse::<u64>().ok()
        }))
        .unwrap_or(0) * 1024;
    println!("{:.4} {} {} {} {}", elapsed.as_nanos() as f64 / iterations as f64,
             ALLOCATIONS.load(Relaxed), PEAK.load(Relaxed), rss, checksum);
}

fn from_hex(hex: &str) -> String {
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn to_hex(text: &str) -> String {
    text.bytes().map(|b| format!("{b:02x}")).collect()
}

macro_rules! dispatch {
    ($port:ident, $args:ident) => {{
        if let Some(cell) = $args.get(2) {
            let iterations = $args[3].parse().unwrap();
            let text = match cell.as_str() {
                "prefix" | "parse-hit" => "chrome:  host::😀 :9007199254740991",
                "parse-bad-number" => "chrome:  host::😀 :9007199254740991\n",
                "parse-unsafe" => "chrome:  host::😀 :9007199254740992",
                "parse-whitespace" => "chrome: \u{feff}\u{200a}\u{a0} :17",
                _ => panic!("unknown cell {cell}"),
            };
            if cell == "prefix" {
                sample(iterations, || u64::from(black_box($port::is_chrome_tab_id(black_box(text)))));
            } else {
                sample(iterations, || {
                    let row = black_box($port::parse_chrome_tab_id(black_box(true), black_box(text)));
                    row.map_or(0, |r| r.tab_id as u64 ^ r.browser_id.len() as u64)
                });
            }
        } else {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                let (kind, hex) = line.split_once('x').unwrap();
                let is_string = kind == "1";
                let text = from_hex(hex);
                let pred = if is_string {
                    if $port::is_chrome_tab_id(&text) { "1" } else { "0" }
                } else {
                    "-"
                };
                match $port::parse_chrome_tab_id(is_string, &text) {
                    Some(row) => println!("{pred}:{}:{}", to_hex(&row.browser_id), row.tab_id),
                    None => println!("{pred}:-"),
                }
            }
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" => dispatch!(hand, args),
        #[cfg(not(hand_only))]
        "pruv" => dispatch!(solution, args),
        lane => panic!("unknown lane {lane}"),
    }
}
