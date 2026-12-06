#[path = "hand/handoffline.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(n: u64) { let live = LIVE.fetch_add(n, Relaxed) + n; PEAK.fetch_max(live, Relaxed); }

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        grow(layout.size() as u64);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(layout.size() as u64, Relaxed);
        grow(size as u64);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Relaxed);
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in text.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn prefix<'a>(input: &'a str, result: &'a str) -> &'a str {
    assert!(input.starts_with(result) && !result.contains('\n'));
    if !result.is_empty() { assert_eq!(input.as_ptr(), result.as_ptr()); }
    result
}

macro_rules! cases {
    ($p:ident, $failure:path) => {
        for line in io::stdin().lock().lines() {
            let line = line.unwrap();
            let mut fields = line.split_whitespace();
            let op = fields.next().unwrap();
            macro_rules! int { () => { fields.next().unwrap().parse::<i64>().unwrap() }; }
            macro_rules! flag { () => { int!() != 0 }; }
            let result = match op {
                "chars" => $p::chars_plan(int!(), flag!()).to_string(),
                "token" => $p::token_plan(int!(), flag!()).to_string(),
                "handoff" => csv($p::handoff_plan(
                    flag!(), flag!(), int!(), int!(), flag!(), int!(), int!(), flag!(),
                    int!(), int!(), int!(), int!(), flag!(), flag!(),
                ).as_slice()),
                "compaction" => csv($p::compaction_plan(
                    flag!(), int!(), flag!(), flag!(), flag!(), flag!(), int!(), int!(),
                    flag!(), flag!(), int!(), flag!(), int!(), flag!(), int!(),
                    flag!(), int!(), flag!(),
                ).as_slice()),
                "failure" => {
                    let wire = fields.next().unwrap();
                    let bytes: Vec<_> = if wire == "-" { Vec::new() } else {
                        (0..wire.len()).step_by(2)
                            .map(|i| u8::from_str_radix(&wire[i..i+2], 16).unwrap()).collect()
                    };
                    let text = std::str::from_utf8(&bytes).unwrap();
                    hex(prefix(text, $failure(text)))
                }
                _ => panic!("unknown operation {op}"),
            };
            assert!(fields.next().is_none());
            println!("{result}");
        }
    };
}

fn csv(values: &[i64]) -> String {
    let mut out = String::new();
    for (index, value) in values.iter().enumerate() {
        if index > 0 { out.push(','); }
        write!(out, "{value}").unwrap();
    }
    out
}

#[cfg(not(hand_only))]
use pruv::failure_line as pruv_failure;

fn sample(iterations: u64, mut call: impl FnMut() -> u64) {
    let before = ALLOCS.load(Relaxed);
    let live0 = LIVE.load(Relaxed);
    PEAK.store(live0, Relaxed);
    let start = Instant::now();
    let mut sum = 0_u64;
    for _ in 0..iterations { sum = sum.wrapping_add(black_box(call())); }
    let ns = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - before;
    println!("{} {} {sum} {}", ns as f64 / iterations as f64, allocations as f64 / iterations as f64, PEAK.load(Relaxed) - live0);
}

fn checksum(values: &[i64]) -> u64 {
    values.iter().fold(0, |sum, &n| sum.wrapping_mul(31).wrapping_add(n as u64))
}

macro_rules! perf {
    ($p:ident, $failure:path, $cell:expr, $iterations:expr) => {
        match $cell {
            "compaction-tiny" => sample($iterations, || {
                let (pre, post) = black_box((10500, 9999));
                checksum($p::compaction_plan(false, 4, false, false, false, false, 0, 0,
                    false, true, pre, true, post, false, 0, false, 0, true).as_slice())
            }),
            "handoff-M" => sample($iterations, || {
                let chars = black_box(10500);
                checksum($p::handoff_plan(true, true, 7, 2, true, 4, 8, true, 7,
                    3, 2, chars, true, true).as_slice())
            }),
            "failure-L" => {
                let text = format!("{}😀\n{}", "a한".repeat(2000), "rest".repeat(2000));
                let result = prefix(&text, $failure(&text));
                // Check the complete output once, then time the borrowed view.
                let digest = result.bytes().fold(0_u64,
                    |sum, byte| sum.wrapping_mul(31).wrapping_add(u64::from(byte)));
                sample($iterations, || {
                    let view = black_box($failure(black_box(text.as_str())));
                    digest.wrapping_add(view.len() as u64)
                });
            }
            _ => panic!("unknown timing cell"),
        }
    };
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" if args.len() == 2 => cases!(hand, hand::failure_line),
        "hand" => perf!(hand, hand::failure_line, args[2].as_str(), args[3].parse().unwrap()),
        #[cfg(not(hand_only))]
        "pruv" if args.len() == 2 => cases!(pruv, pruv_failure),
        #[cfg(not(hand_only))]
        "pruv" => perf!(pruv, pruv_failure, args[2].as_str(), args[3].parse().unwrap()),
        _ => panic!("unknown lane"),
    }
}
