#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn number(value: &str) -> i64 { value.parse().unwrap() }
fn flag(value: &str) -> bool { value == "1" }
fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn ints(value: &str) -> Vec<i64> {
    if value == "-" { return Vec::new(); }
    value.split(',').map(|x| x.parse().unwrap()).collect()
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    macro_rules! both {
        ($entry:ident($($arg:expr),* $(,)?)) => {
            format!("{}|{}", hand::$entry($($arg),*), sol::$entry($($arg),*))
        };
    }
    match w[0] {
        "G" => {
            let (text, offset) = (string(w[1]), number(w[2]));
            let a = hand::page_bounds(&text, offset);
            let b = sol::page_bounds(&text, offset);
            format!("{},{},{},{}|{},{},{},{}", a.start_byte, a.end_byte, a.start_units, a.next_units,
                b.start_byte, b.end_byte, b.start_units, b.next_units)
        }
        "D" => both!(direct_pick(&ints(w[1]))),
        "R" => both!(retry_pick(flag(w[1]), flag(w[2]), &ints(w[3]), &ints(w[4]))),
        _ => panic!("unknown case {}", w[0]),
    }
}

fn measure(name: &str, rounds: usize, calls: usize, call: impl Fn() -> i64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut sum = 0;
    black_box(call());
    for _ in 0..rounds {
        let start = Instant::now();
        sum = 0;
        for _ in 0..calls { sum += black_box(call()); }
        samples.push(start.elapsed().as_nanos());
    }
    samples.sort_unstable();
    let median = samples[rounds / 2];
    println!("{{\"lane\":\"{name}\",\"calls\":{calls},\"median_ns\":{median},\"check\":{sum}}}");
}

fn perf(rounds: usize) {
    // L: 1 MiB of astral characters (4 bytes, 2 units each), offset in the middle; M: 40 KB, first page.
    let big: String = "\u{1f600}".repeat(262_144);
    let mid: String = "a\u{10000}b".repeat(8_000);
    let small_a: Vec<i64> = (0..8).map(|i| (i == 7) as i64).collect();
    let before: Vec<i64> = (0..8).map(|i| (i < 7) as i64).collect();
    let lineage: Vec<i64> = vec![1; 8];
    macro_rules! lanes {
        ($module:ident) => {
            measure(concat!("page_bounds_L_", stringify!($module)), rounds, 50, || { let p = $module::page_bounds(black_box(&big), black_box(262_144)); p.end_byte + p.next_units });
            measure(concat!("page_bounds_M_", stringify!($module)), rounds, 2_000, || { let p = $module::page_bounds(black_box(&mid), 0); p.end_byte + p.next_units });
            measure(concat!("direct_pick_tiny_", stringify!($module)), rounds, 2_000_000, || $module::direct_pick(black_box(&small_a)));
            measure(concat!("retry_pick_tiny_", stringify!($module)), rounds, 2_000_000, || $module::retry_pick(black_box(true), false, black_box(&before), &lineage));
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
