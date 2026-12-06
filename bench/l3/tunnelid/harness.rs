#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(token: &str) -> String {
    if token == "~" { return String::new(); }
    let bytes = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

trait Bytes { fn u8s(&self) -> &[u8]; }
impl Bytes for String { fn u8s(&self) -> &[u8] { self.as_bytes() } }
#[cfg(llvm)]
impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn u8s(&self) -> &[u8] { self.as_slice() } }

fn hex(value: &[u8]) -> String {
    if value.is_empty() { return "~".into(); }
    value.iter().map(|byte| format!("{byte:02x}")).collect()
}

macro_rules! cases {
    ($lane:ident, $line:expr) => {{
        let fields: Vec<_> = $line.split_whitespace().collect();
        let flag = || fields[1] == "1";
        let count = || fields[2].parse().unwrap();
        match fields[0] {
            "P" => $lane::is_ip(&decode(fields[1])).to_string(),
            "I" => hex($lane::ts_identity(&decode(fields[1])).u8s()),
            "T" => hex($lane::ts_login(flag(), count(), &decode(fields[3])).u8s()),
            "C" => hex($lane::cf_source(flag(), count(), &decode(fields[3])).u8s()),
            _ => panic!("unknown case"),
        }
    }};
}

fn measure(name: &str, lane: &str, rounds: usize, calls: usize, mut batch: impl FnMut() -> usize) {
    black_box(batch());
    let mut times = Vec::with_capacity(rounds);
    let mut check = 0;
    let start_allocs = ALLOCS.load(Ordering::Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        check = black_box(batch());
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Ordering::Relaxed) - start_allocs;
    times.sort_unstable();
    let median = times[rounds / 2];
    let per_call = median as f64 / calls as f64;
    let allocs_per_round = allocs as f64 / rounds as f64;
    println!(
        "{{\"name\":\"{name}\",\"lane\":\"{lane}\",\"calls\":{calls},\"median_ns\":{median},\"per_call_ns\":{per_call},\"allocs_per_round\":{allocs_per_round},\"check\":{check}}}"
    );
}

macro_rules! measure_both {
    ($name:expr, $rounds:expr, $calls:expr, |$lane:ident| $batch:expr) => {
        measure($name, "hand", $rounds, $calls, { use crate::hand as $lane; $batch });
        measure($name, "pruv", $rounds, $calls, { use crate::sol as $lane; $batch });
    };
}

fn perf(rounds: usize, cell: &str) {
    match cell {
        "M" => {
            let inputs: Vec<_> = (0..100_000)
                .map(|i| match i % 3 {
                    0 => format!("10.{}.{}.{}", i >> 16, (i >> 8) & 255, i & 255),
                    1 => format!("2001:DB8::{:x}:{:x}%en0", i >> 16, i & 65535),
                    _ => format!("2001:g{i:x}::junk"),
                })
                .collect();
            measure_both!("is_ip", rounds, inputs.len(), |lane| || {
                inputs.iter().map(|value| lane::is_ip(black_box(value)) as usize).sum()
            });
            let calls = 4096;
            measure_both!("cf_source_tiny", rounds, calls, |lane| || {
                (0..calls).map(|i| {
                    let value = if i % 2 == 0 { " ::ABCD " } else { " 01.0.0.1 " };
                    black_box(lane::cf_source(true, 1, black_box(value))).len()
                }).sum()
            });
            measure_both!("ts_identity_tiny", rounds, calls, |lane| || {
                (0..calls).map(|i| {
                    let login = if i % 2 == 0 { "alice@example.com" } else { "" };
                    black_box(lane::ts_identity(black_box(login))).len()
                }).sum()
            });
        }
        "L" => {
            let login = format!(" \t{}\r ", "aBc-XYZ0-é".repeat(10_000));
            let junk = "2001:DB8::1g".repeat(8_334);
            let calls = 32;
            measure_both!("ts_login_long", rounds, calls, |lane| || {
                (0..calls).map(|_| black_box(lane::ts_login(false, 1, black_box(&login))).len()).sum()
            });
            measure_both!("cf_source_long_junk", rounds, calls, |lane| || {
                (0..calls).map(|_| black_box(lane::cf_source(true, 1, black_box(&junk))).len()).sum()
            });
        }
        _ => panic!("expected M or L"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                println!("{}\t{}", cases!(hand, line), cases!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases FILE | perf ROUNDS CELL"),
    }
}
