#[path = "hand/uploadnames.rs"]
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

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn unhex(wire: &str) -> String {
    if wire == "-" { return String::new(); }
    assert_eq!(wire.len() % 2, 0);
    let bytes = (0..wire.len()).step_by(2)
        .map(|i| u8::from_str_radix(&wire[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! cases {
    ($p:ident, $bytes:ident) => {
        for line in io::stdin().lock().lines() {
            let line = line.unwrap();
            let mut fields = line.split_whitespace();
            let op = fields.next().unwrap();
            macro_rules! int { () => { fields.next().unwrap().parse::<i64>().unwrap() }; }
            macro_rules! text { () => { unhex(fields.next().unwrap()) }; }
            let result = match op {
                "copy" => hex($p::copy_name(&text!()).$bytes()),
                "ext" => $p::ext_start(&text!()).to_string(),
                "unique-n" => $p::unique_n(&text!(), &text!()).to_string(),
                "unique-name" => hex($p::unique_name(&text!(), &text!()).$bytes()),
                "record" => $p::same_record(int!() != 0, int!(), int!() != 0,
                    &text!(), int!(), &text!()).to_string(),
                _ => panic!("unknown case operation"),
            };
            assert!(fields.next().is_none());
            println!("{result}");
        }
    };
}

fn sample(iterations: u64, mut call: impl FnMut() -> u64) {
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut sum = 0_u64;
    for _ in 0..iterations { sum = sum.wrapping_add(black_box(call())); }
    let ns = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - before;
    println!("{} {} {sum}", ns as f64 / iterations as f64, allocations as f64 / iterations as f64);
}

fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |sum, &byte| sum.wrapping_mul(31).wrapping_add(u64::from(byte)))
}

macro_rules! perf {
    ($p:ident, $bytes:ident, $cell:expr, $iterations:expr) => {
        match $cell {
            "unique-L" => {
                let taken = std::iter::once("a.txt".to_string())
                    .chain((2..=301).map(|n| format!("a ({n}).txt")))
                    .collect::<Vec<_>>().join("\n");
                sample($iterations, || {
                    let name = $p::unique_name(black_box("a.txt"), black_box(taken.as_str()));
                    checksum(name.$bytes())
                });
            }
            "copy-tiny" => sample($iterations, || {
                let name = $p::copy_name(black_box("report.pdf"));
                checksum(name.$bytes())
            }),
            "copy-M" => {
                let input = "  ./folder\\한😀.pdf ".repeat(48);
                sample($iterations, || {
                    let name = $p::copy_name(black_box(input.as_str()));
                    checksum(name.$bytes())
                });
            }
            _ => panic!("unknown timing cell"),
        }
    };
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" if args.len() == 2 => cases!(hand, as_bytes),
        "hand" => perf!(hand, as_bytes, args[2].as_str(), args[3].parse().unwrap()),
        #[cfg(all(not(hand_only), not(llvm)))]
        "pruv" if args.len() == 2 => cases!(pruv, as_bytes),
        #[cfg(all(not(hand_only), not(llvm)))]
        "pruv" => perf!(pruv, as_bytes, args[2].as_str(), args[3].parse().unwrap()),
        // LLVM returns an owned byte buffer for Pruv String.
        #[cfg(all(not(hand_only), llvm))]
        "pruv" if args.len() == 2 => cases!(pruv, as_slice),
        #[cfg(all(not(hand_only), llvm))]
        "pruv" => perf!(pruv, as_slice, args[2].as_str(), args[3].parse().unwrap()),
        _ => panic!("unknown lane"),
    }
}
