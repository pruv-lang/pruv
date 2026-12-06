#![allow(dead_code, unused_imports, unused_variables, unused_mut, unused_parens)]
#[path = "@SOL@"]
mod solution;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static GLOBAL: Counting = Counting;

fn record(size: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    PEAK.fetch_max(LIVE.fetch_add(size, Relaxed) + size, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() { record(layout.size()); }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let next = unsafe { System.realloc(ptr, layout, size) };
        if !next.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            record(size);
        }
        next
    }
}

fn unhex(word: &str) -> String {
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(text: &str) -> String {
    use std::fmt::Write;
    if text.is_empty() { return "-".to_owned(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

trait OutputText {
    fn as_text(&self) -> &str;
}

impl OutputText for String {
    fn as_text(&self) -> &str { self.as_str() }
}

#[cfg(llvm)]
impl OutputText for solution::pruv_owned::PruvOwned<u8> {
    fn as_text(&self) -> &str { std::str::from_utf8(self.as_slice()).unwrap() }
}

fn number(word: &str) -> i64 { word.parse().unwrap() }
fn yes(word: &str) -> bool { word == "1" }

macro_rules! end {
    ($lane:ident, $w:expr) => {{
        let w = $w;
        $lane::window_end(number(w[0]), number(w[1]), number(w[2]), yes(w[3]))
    }};
}

macro_rules! evaluate {
    ($lane:ident, $op:expr, $w:expr) => {{
        let w = $w;
        match $op {
            "auth" => u8::from($lane::auth_rejection(
                number(w[0]), &unhex(w[1]), number(w[2]), &unhex(w[3]),
                number(w[4]), &unhex(w[5]), number(w[6]), &unhex(w[7]),
                number(w[8]), &unhex(w[9]), number(w[10]), &unhex(w[11]))).to_string(),
            "account" => $lane::account_kind(yes(w[0]), number(w[1]), number(w[2])).to_string(),
            "text" => hex($lane::text_keep(&unhex(w[0])).as_text()),
            "limited" => $lane::limited_code(yes(w[0]), yes(w[1]), yes(w[2]), yes(w[3])).to_string(),
            "window" => end!($lane, w).to_string(),
            "reset" => {
                let text = $lane::limits_resets_at(yes(w[0]), end!($lane, &w[1..5]), end!($lane, &w[5..9]));
                let text = text.as_text();
                if text.is_empty() { "-".to_owned() } else { text.to_owned() }
            }
            _ => panic!("Unknown operation {op}", op = $op),
        }
    }};
}

fn peak_rss_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|status| {
            status.lines().find(|line| line.starts_with("VmHWM:"))?
                .split_ascii_whitespace().nth(1)?.parse().ok()
        })
        .unwrap_or(0) // The runner uses wait4 on hosts without /proc.
}

fn smoke<T>(input: &[T], iterations: usize, mut call: impl FnMut(&T) -> i64) {
    let baseline = LIVE.load(Relaxed);
    ALLOCS.store(0, Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    for _ in 0..iterations {
        for item in input {
            black_box(call(black_box(item)));
        }
    }
    let ns = start.elapsed().as_nanos() as f64 / (iterations * input.len()) as f64;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    let allocs = ALLOCS.load(Relaxed);
    println!("{ns:.4} {} {allocs} {peak}", peak_rss_kib());
}

macro_rules! bench_lane {
    ($lane:ident, $cell:expr) => {
        match $cell {
            "limited_code-M" => {
                let mut grid = Vec::with_capacity(8192);
                for window in 0..512 {
                    for mask in 0..16 {
                        grid.push((mask & 1 != 0, mask & 2 != 0, mask & 4 != 0,
                            mask & 8 != 0 && window % 3 != 0));
                    }
                }
                smoke(&grid, 1024, |&(v, k, a, r)| $lane::limited_code(v, k, a, r));
            }
            "account_kind-tiny" => {
                let rows = [(true, 1, 0), (false, 1, 0), (true, 0, 0), (true, 1, 2), (true, 2, 3)];
                smoke(&rows, 1_000_000, |&(v, a, t)| $lane::account_kind(v, a, t));
            }
            "auth_rejection-tiny" => {
                let rows = [(0, ""), (2, "uNaUtHoRiZeD"), (2, "401"), (2, "unauthorized!"), (1, "")];
                smoke(&rows, 1_000_000, |&(k, t)| i64::from($lane::auth_rejection(
                    0, "", 2, "other", 0, "", k, t, 0, "", 0, "")));
            }
            "window_end-tiny" => {
                let rows = [(99, 1, 30, true), (100, 1, 50, true), (0, 2, 60, true), (0, 0, 60, true),
                    (100, 1, 9007199254740992, true), (100, 1, 0, false)];
                smoke(&rows, 1_000_000, |&(p, k, r, i)| $lane::window_end(p, k, r, i));
            }
            _ => panic!("Unknown cell"),
        }
    };
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [cmd, lane, cell] = args.as_slice() {
        assert_eq!(cmd, "bench");
        match lane.as_str() {
            "hand" => bench_lane!(hand, cell.as_str()),
            "pruv" => bench_lane!(solution, cell.as_str()),
            _ => panic!("Unknown lane"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut parts = line.split_ascii_whitespace();
        let operation = parts.next().unwrap();
        let words: Vec<_> = parts.collect();
        let hand = evaluate!(hand, operation, words.as_slice());
        let pruv = evaluate!(solution, operation, words.as_slice());
        println!("{hand}|{pruv}");
    }
}
