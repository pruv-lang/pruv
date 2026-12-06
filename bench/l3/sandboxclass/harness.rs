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
fn entries(value: &str) -> Vec<i64> {
    if value.is_empty() { return Vec::new(); }
    value.split(',').map(number).collect()
}
fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn joined(values: &[i64]) -> String {
    values.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    macro_rules! both {
        ($show:expr, $entry:ident($($arg:expr),* $(,)?)) => {
            format!("{}|{}", $show(hand::$entry($($arg),*)), $show(sol::$entry($($arg),*)))
        };
    }
    macro_rules! line_of {
        ($module:ident, $text:expr) => {{
            let l = $module::first_line($text);
            format!("{},{},{},{},{}", l.start, l.len, l.second, l.second_len, l.join as i64)
        }};
    }
    match w[0] {
        "K" => {
            macro_rules! constants {
                ($module:ident) => {
                    joined(&[$module::timeout_ms(), $module::max_output(), $module::cache_ms(),
                             $module::cache_failed_ms(), $module::cache_limit(),
                             $module::max_policy_files(), $module::max_policy_bytes()])
                };
            }
            format!("{}|{}", constants!(hand), constants!(sol))
        }
        "G" => {
            let text = string(w[1]);
            both!(|b: bool| b.to_string(), argument_rejected(&text))
        }
        "C" => {
            let output = string(w[3]);
            both!(|n: i64| n.to_string(),
                  classify_code(number(w[1]), number(w[2]), &output, number(w[4]), flag(w[5]),
                                flag(w[6]), flag(w[7]), number(w[8])))
        }
        "L" => {
            let text = string(w[1]);
            format!("{}|{}", line_of!(hand, &text), line_of!(sol, &text))
        }
        "F" => both!(|b: bool| b.to_string(), cache_fresh(number(w[1]), flag(w[2]))),
        "O" => {
            let order = entries(w[1]);
            let key = number(w[2]);
            format!("{}|{}", joined(&hand::remember_order(&order, key)),
                    joined(sol::remember_order(&order, key).as_slice()))
        }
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
    // Long probe output near MAX_OUTPUT without the interesting word until the end (full ladder scan).
    let mut output = "unrelated codex noise line\n".repeat(150);
    output.push_str("bwrap: setting up uid map: Permission denied");
    // Many blank lines before the first real line, then a colon-joined second line.
    let blanks = format!("{}error: not provided:\n{}tail text\n", " \r\n\t\n".repeat(800), "\n".repeat(100));
    let order: Vec<i64> = (1..=8).collect();
    macro_rules! lanes {
        ($module:ident) => {
            measure(concat!("classify_M_", stringify!($module)), rounds, 2_000, || {
                $module::classify_code(black_box(1), 0, black_box(&output), 1, true, true, false, black_box(1))
            });
            measure(concat!("first_line_L_", stringify!($module)), rounds, 2_000, || {
                let l = $module::first_line(black_box(&blanks));
                l.start + l.len + l.second + l.second_len + l.join as i64
            });
            measure(concat!("cache_fresh_tiny_", stringify!($module)), rounds, 1_000_000, || {
                $module::cache_fresh(black_box(59_999), black_box(true)) as i64
            });
            measure(concat!("remember_order_", stringify!($module)), rounds, 100_000, || {
                $module::remember_order(black_box(&order), black_box(9)).as_slice().len() as i64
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
