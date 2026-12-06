#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

trait Bytes { fn u8s(&self) -> &[u8]; }
impl Bytes for String { fn u8s(&self) -> &[u8] { self.as_bytes() } }
#[cfg(llvm)]
impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn u8s(&self) -> &[u8] { self.as_slice() } }

fn number(value: &str) -> i64 { value.parse().unwrap() }
fn flag(value: &str) -> bool { value == "1" }
fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn lens(value: &str) -> Vec<i64> {
    if value == "-" { return Vec::new(); }
    value.split(',').map(|v| v.parse().unwrap()).collect()
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    macro_rules! both {
        ($entry:ident($($arg:expr),* $(,)?)) => {
            format!("{}|{}", hand::$entry($($arg),*), sol::$entry($($arg),*))
        };
    }
    macro_rules! both_text {
        ($entry:ident($($arg:expr),* $(,)?)) => {
            format!("{}|{}", hex(hand::$entry($($arg),*).u8s()), hex(sol::$entry($($arg),*).u8s()))
        };
    }
    match w[0] {
        "F" => both!(compact_failure(&string(w[1]))),
        "R" => both_text!(compact_reason(&string(w[1]))),
        "K" => both!(summary_keep(&string(w[1]))),
        "M" => {
            let l = lens(w[4]);
            both_text!(message_text(number(w[1]), &string(w[2]), &string(w[3]), &l))
        }
        "C" => both!(count_opt(number(w[1]), number(w[2]))),
        "Z" => both!(count_or_zero(number(w[1]), number(w[2]))),
        "A" => both_text!(minimal_args(&string(w[1]), &string(w[2]), &string(w[3]))),
        _ => panic!("unknown case {}", w[0]),
    }
}

fn measure(name: &str, rounds: usize, calls: usize, call: impl Fn() -> i64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut sum = 0;
    black_box(call());
    let start_allocations = ALLOCATIONS.load(Ordering::Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        sum = 0;
        for _ in 0..calls { sum += black_box(call()); }
        samples.push(start.elapsed().as_nanos());
    }
    let allocations = ALLOCATIONS.load(Ordering::Relaxed) - start_allocations;
    samples.sort_unstable();
    let median = samples[rounds / 2];
    println!("{{\"lane\":\"{name}\",\"calls\":{calls},\"median_ns\":{median},\"allocations\":{allocations},\"check\":{sum}}}");
}

fn perf(rounds: usize) {
    // M cells (LMAPJE-P1 / LMAPKR-P1): a 4 MiB raw with the needle at the end, a 4 MiB text, 20000 blocks, one tiny argv.
    let raw = format!("{}Not enough messages", "x".repeat(4 << 20));
    let text = "한글 😀 abc ".repeat(300_000);
    let blocks: Vec<String> = (0..20_000).map(|i| format!("block {i} 한글")).collect();
    let joined: String = blocks.concat();
    let block_lens: Vec<i64> = blocks.iter().map(|b| b.len() as i64).collect();
    let json = "{\"permissions\":{\"ask\":[]}}";
    macro_rules! lanes {
        ($module:ident) => {
            measure(concat!("compact_failure_M_", stringify!($module)), rounds, 20, || $module::compact_failure(black_box(&raw)));
            measure(concat!("compact_reason_M_", stringify!($module)), rounds, 200, || $module::compact_reason(black_box(&raw)).u8s().len() as i64);
            measure(concat!("summary_keep_M_", stringify!($module)), rounds, 200, || $module::summary_keep(black_box(&text)));
            measure(concat!("message_text_M_", stringify!($module)), rounds, 20, || $module::message_text(2, "", black_box(&joined), black_box(&block_lens)).u8s().len() as i64);
            measure(concat!("minimal_args_tiny_", stringify!($module)), rounds, 200_000, || $module::minimal_args(black_box("opus"), black_box("0123"), black_box(json)).u8s().len() as i64);
        };
    }
    lanes!(hand);
    lanes!(sol);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                println!("{}", case(&line.unwrap()));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases | perf <rounds>"),
    }
}
