#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, Read};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(n: usize) {
    let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
    PEAK.fetch_max(now, Ordering::Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        grow(l.size());
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        grow(n);
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(value: &str) -> Vec<u8> {
    if value == "-" { return Vec::new(); }
    (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}

fn option<T: std::str::FromStr>(word: &str) -> Option<T>
where T::Err: std::fmt::Debug {
    if word == "-" { None } else { Some(word.parse().unwrap()) }
}

fn slice(bytes: &[u8], offset: usize, length: usize) -> &[u8] {
    &bytes[offset..offset + length]
}

macro_rules! cases {
    ($lane:ident, $input:expr) => {
        for line in $input.lines() {
            let mut words = line.split_ascii_whitespace();
            let kind = words.next().unwrap();
            let bytes = unhex(words.next().unwrap());
            if kind == "cut" {
                let edge = words.next().unwrap().parse().unwrap();
                println!("[{},{},{}]", $lane::whole_len(&bytes),
                    $lane::cut_before(&bytes, edge), $lane::cut_after(&bytes));
                continue;
            }
            assert_eq!(kind, "around");
            let block_size: usize = words.next().unwrap().parse().unwrap();
            let target = words.next().unwrap().parse().unwrap();
            let before = option(words.next().unwrap());
            let after = option(words.next().unwrap());
            let max = option(words.next().unwrap());
            let range = $lane::around_range(target, before, after, max);
            let mut scan = $lane::new_scan(range.from, range.target, range.to);
            for block in bytes.chunks(block_size) {
                $lane::scan_block(&mut scan, block);
            }
            let totals = $lane::around_totals(scan, bytes.len());
            let Some(window) = totals.window else {
                println!(r#"{{"ok":false,"totalLines":{},"from":0,"to":0,"target":0,"truncated":false,"bytes":0,"hex":"","targetTruncated":false}}"#,
                    totals.total_lines);
                continue;
            };
            let plan = $lane::split_budget(window.start_offset, window.target_start,
                window.target_end, window.end, range.max_bytes);
            let before_at = window.target_start - plan.before_len;
            let mut before = slice(&bytes, before_at, plan.before_len);
            if plan.before_cut {
                before = &before[$lane::cut_before(before, bytes[before_at - 1])..];
            }
            let mut target = slice(&bytes, window.target_start, plan.target_len);
            if plan.target_cut { target = &target[..$lane::whole_len(target)]; }
            let mut after = slice(&bytes, window.target_end, plan.after_len);
            if plan.after_cut { after = &after[..$lane::cut_after(after)]; }
            let mut used = Vec::with_capacity(before.len() + target.len() + after.len());
            for piece in [before, target, after] { used.extend_from_slice(piece); }
            let text = String::from_utf8_lossy(&used);
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
            let result = $lane::window_lines(text, used.len(), window.shown,
                $lane::count_lf(before), totals.total_lines);
            let mut hex = String::new();
            for byte in &used { write!(&mut hex, "{byte:02x}").unwrap(); }
            println!(r#"{{"ok":true,"totalLines":{},"from":{},"to":{},"target":{},"truncated":{},"bytes":{},"hex":"{}","targetTruncated":{}}}"#,
                totals.total_lines, result.from, result.to, window.shown,
                plan.before_cut || plan.after_cut || plan.target_cut, used.len(), hex, plan.target_cut);
        }
    };
}

fn sample(calls: usize, mut call: impl FnMut()) -> f64 {
    let start = Instant::now();
    for _ in 0..calls { call(); }
    start.elapsed().as_nanos() as f64 / calls as f64
}

fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_unstable_by(|a, b| a.total_cmp(b));
    samples[samples.len() / 2]
}

const CELLS: [(&str, usize); 3] = [("scan", 32), ("split", 1_000_000), ("whole", 1_000_000)];

// One timed or counted run of a smoke cell for one lane; the block is built once outside.
macro_rules! cell {
    ($lane:ident, $name:expr, $calls:expr, $block:expr) => {
        match $name {
            "scan" => sample($calls, || {
                let mut scan = $lane::new_scan(1, 100, 200);
                $lane::scan_block(&mut scan, black_box(&$block));
                black_box(scan);
            }),
            "split" => sample($calls, || {
                black_box($lane::split_budget(black_box(0), black_box(12), black_box(23),
                    black_box(70), black_box(31)));
            }),
            "whole" => sample($calls, || {
                black_box($lane::whole_len(black_box(b"short\xe2\x82")));
            }),
            _ => panic!("unknown cell"),
        }
    };
}

fn make_block() -> Vec<u8> {
    let mut block = vec![b'x'; hand::read_block()];
    for line in block.chunks_mut(16) { line[15] = b'\n'; }
    block
}

// Hand and Pruv alternate inside every round; the order flips each round.
#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use sol as pruv;
    let block = make_block();
    for (name, calls) in CELLS {
        let mut h = Vec::with_capacity(rounds);
        let mut p = Vec::with_capacity(rounds);
        for round in 0..rounds {
            if round % 2 == 0 {
                h.push(cell!(hand, name, calls, block));
                p.push(cell!(pruv, name, calls, block));
            } else {
                p.push(cell!(pruv, name, calls, block));
                h.push(cell!(hand, name, calls, block));
            }
        }
        let (h, p) = (median(h), median(p));
        println!("{name} {h:.3} {p:.3}");
    }
}

// Allocations and peak heap growth of one cell on one lane, in a process of its own (run.py reads its max RSS).
#[cfg(not(hand_only))]
fn memory(name: &str, lane: &str) {
    use sol as pruv;
    let block = make_block();
    let calls = CELLS.iter().find(|c| c.0 == name).unwrap().1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let allocs = ALLOCS.load(Ordering::Relaxed);
    match lane {
        "hand" => { cell!(hand, name, calls, block); }
        "pruv" => { cell!(pruv, name, calls, block); }
        _ => panic!("expected lane"),
    }
    println!("{} {}", ALLOCS.load(Ordering::Relaxed) - allocs, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        #[cfg(not(hand_only))]
        Some("perf") => {
            let rounds = args.next().unwrap().parse().unwrap();
            assert!(rounds > 0);
            perf(rounds);
        }
        #[cfg(not(hand_only))]
        Some("mem") => {
            let name = args.next().unwrap();
            memory(&name, &args.next().unwrap());
        }
        Some("cases") => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).unwrap();
            match args.next().as_deref() {
                Some("hand") => cases!(hand, input),
                #[cfg(not(hand_only))]
                Some("pruv") => cases!(sol, input),
                _ => panic!("expected lane"),
            }
        }
        _ => panic!("expected cases, perf or mem"),
    }
}
