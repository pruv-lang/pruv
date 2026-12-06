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

fn number(value: &str) -> i64 { value.parse().unwrap() }
fn flag(value: &str) -> bool { value == "1" }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    macro_rules! both {
        ($entry:ident($($arg:expr),* $(,)?)) => {
            format!("{}|{}", hand::$entry($($arg),*), sol::$entry($($arg),*))
        };
    }
    match w[0] {
        "G" => both!(consume_gate(flag(w[1]), flag(w[2]), number(w[3]), flag(w[4]), flag(w[5]), flag(w[6]), flag(w[7]),
                                  flag(w[8]), flag(w[9]), flag(w[10]), flag(w[11]), number(w[12]), flag(w[13]))),
        "L" => both!(limits_read(flag(w[1]), flag(w[2]))),
        "A" => both!(after_send(flag(w[1]), number(w[2]), flag(w[3]), flag(w[4]))),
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
    // The piece is tiny: only tiny-call cells are honest (LMAPJE-P1 / LMAPKR-P1).
    macro_rules! lanes {
        ($module:ident) => {
            measure(concat!("consume_gate_tiny_", stringify!($module)), rounds, 1_000_000, || {
                $module::consume_gate(true, black_box(false), 0, true, true, false, false, false, false, false,
                                      true, black_box(3), black_box(false))
            });
            measure(concat!("limits_read_tiny_", stringify!($module)), rounds, 1_000_000, || {
                $module::limits_read(black_box(false), black_box(true)) as i64
            });
            measure(concat!("after_send_tiny_", stringify!($module)), rounds, 1_000_000, || {
                $module::after_send(black_box(false), black_box(0), false, black_box(true))
            });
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
