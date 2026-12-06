#[path = "hand/handoffdraft.rs"]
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
                "tokens" => $p::tokens_of(&text!()).to_string(),
                "budget" => $p::handoff_budget(int!(), int!(), int!(), int!(), int!()).to_string(),
                "kept" => csv($p::kept_from(&text!(), int!()).as_slice()),
                "draft" => hex($p::draft_text(&text!(), int!(), &text!(), int!(), int!() != 0).$bytes()),
                _ => panic!("unknown case operation"),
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

fn sample(iterations: u64, mut call: impl FnMut() -> u64) {
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut sum = 0_u64;
    for _ in 0..iterations { sum = sum.wrapping_add(black_box(call())); }
    let ns = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - before;
    println!("{} {} {sum}", ns as f64 / iterations as f64, allocations as f64 / iterations as f64);
}

fn checksum(values: &[i64]) -> u64 {
    values.iter().fold(0, |sum, &n| sum.wrapping_mul(31).wrapping_add(n as u64))
}

fn long_lines() -> String {
    (0..20_000).map(|i| format!("keep {i:05}")).collect::<Vec<_>>().join("\n")
}

macro_rules! perf {
    ($p:ident, $bytes:ident, $cell:expr, $iterations:expr) => {
        match $cell {
            "kept-L" => {
                let lines = long_lines();
                let digest = checksum($p::kept_from(&lines, 80_000).as_slice());
                sample($iterations, || {
                    let kept = black_box($p::kept_from(black_box(lines.as_str()), black_box(80_000)));
                    digest.wrapping_add(kept.len() as u64)
                });
            }
            "draft-L" => {
                let lines = long_lines();
                let request = "다시 보낼 요청\n".repeat(4_000);
                let draft = $p::draft_text(&lines, 80_000, &request, 1, true);
                let digest = draft.$bytes().iter().fold(0_u64,
                    |sum, &byte| sum.wrapping_mul(31).wrapping_add(u64::from(byte)));
                sample($iterations, || {
                    let draft = black_box($p::draft_text(black_box(lines.as_str()), black_box(80_000),
                        black_box(request.as_str()), black_box(1), black_box(true)));
                    digest.wrapping_add(draft.len() as u64)
                });
            }
            "tokens-tiny" => sample($iterations, || {
                $p::tokens_of(black_box("keep this instruction: use UTF-8 한😀")) as u64
            }),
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
