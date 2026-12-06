#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn number(value: &str) -> i64 { value.parse().unwrap() }
fn flag(value: &str) -> bool { value == "1" }
fn ints(value: &str) -> Vec<i64> {
    if value == "-" { return Vec::new(); }
    value.split(',').map(|x| x.parse().unwrap()).collect()
}
// The batch result is a Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm; both are read as a slice.
trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@
fn show(list: &[i64]) -> String { list.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    macro_rules! both {
        ($entry:ident($($arg:expr),* $(,)?)) => {
            format!("{}|{}", hand::$entry($($arg),*), sol::$entry($($arg),*))
        };
    }
    match w[0] {
        "H" => both!(home_pick(&ints(w[1]), &ints(w[2]))),
        "S" => both!(stamp_verdict(flag(w[1]), flag(w[2]), flag(w[3]), flag(w[4]), flag(w[5]), flag(w[6]))),
        "B" => {
            let (a, b, c, d, e, f) = (ints(w[1]), ints(w[2]), ints(w[3]), ints(w[4]), ints(w[5]), ints(w[6]));
            format!("{}|{}", show(hand::stamp_batch(&a, &b, &c, &d, &e, &f).ints()), show(sol::stamp_batch(&a, &b, &c, &d, &e, &f).ints()))
        }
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
    // L: 10,000 projects, every one contains the target, lengths grow (the last wins); M: 10,000 sessions of mixed kinds.
    let lens: Vec<i64> = (0..10_000).map(|i| 10 + i as i64 / 3).collect();
    let within: Vec<i64> = (0..10_000).map(|i| (i % 7 != 0) as i64).collect();
    let temporary: Vec<i64> = (0..10_000).map(|i| (i % 11 == 0) as i64).collect();
    let terminal: Vec<i64> = (0..10_000).map(|i| (i % 13 == 0) as i64).collect();
    let has: Vec<i64> = (0..10_000).map(|i| (i % 3 != 0) as i64).collect();
    let dev: Vec<i64> = (0..10_000).map(|i| (i % 5 < 3) as i64).collect();
    let prev: Vec<i64> = (0..10_000).map(|i| (i % 5 == 3) as i64).collect();
    let same: Vec<i64> = (0..10_000).map(|i| (i % 2 == 0) as i64).collect();
    macro_rules! lanes {
        ($module:ident) => {
            measure(concat!("home_pick_L_", stringify!($module)), rounds, 2_000, || $module::home_pick(black_box(&lens), black_box(&within)));
            measure(concat!("stamp_batch_M_", stringify!($module)), rounds, 500, || { let r = $module::stamp_batch(black_box(&temporary), &terminal, &has, &dev, &prev, &same); r.ints().iter().sum::<i64>() });
            measure(concat!("stamp_verdict_tiny_", stringify!($module)), rounds, 5_000_000, || $module::stamp_verdict(black_box(false), black_box(false), true, black_box(true), false, black_box(false)));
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
