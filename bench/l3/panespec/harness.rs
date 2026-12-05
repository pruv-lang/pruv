#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
@SOLUTION@

use std::hint::black_box;
use std::io::{BufRead, BufReader};
use std::time::Instant;

trait Output {
    fn values(&self) -> &[i64];
}

impl Output for Vec<i64> {
    fn values(&self) -> &[i64] { self }
}

@OUTIMPL@

fn show(out: impl Output) -> String {
    out.values().iter().map(i64::to_string).collect::<Vec<_>>().join(" ")
}

fn cases(path: &str) {
    let file = std::fs::File::open(path).unwrap();
    for line in BufReader::new(file).lines() {
        let line = line.unwrap();
        let (count, hex) = line.split_once(' ').unwrap();
        let count = count.parse().unwrap();
        let bytes: Vec<u8> = hex.as_bytes().chunks_exact(2).map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
        }).collect();
        let text = std::str::from_utf8(&bytes).unwrap();
        println!("{}\t{}", show(hand::parse_layout(text, count)), show(sol::parse_layout(text, count)));
    }
}

fn time<T>(f: impl Fn(&str, i64) -> T, text: &str, count: i64, calls: usize) -> f64 {
    let start = Instant::now();
    for _ in 0..calls {
        black_box(f(black_box(text), black_box(count)));
    }
    start.elapsed().as_secs_f64()
}

fn perf(rounds: usize) {
    let medium = format!("h[{}]", (1..=16).map(|i| i.to_string()).collect::<Vec<_>>().join(","));
    let deep = format!("{}+", "h[".repeat(10_000));
    let spaces = " ".repeat(100_000);
    for (name, text, count, calls) in [
        ("M / 16 panes", medium.as_str(), 16, 1_000_000),
        ("L / nesting", deep.as_str(), 0, 200),
        ("L / whitespace", spaces.as_str(), 0, 200),
    ] {
        for round in 0..rounds {
            let run_hand = || time(hand::parse_layout, text, count, calls);
            let run_pruv = || time(sol::parse_layout, text, count, calls);
            let (hand, pruv) = if round % 2 == 0 {
                (run_hand(), run_pruv())
            } else {
                let pruv = run_pruv();
                (run_hand(), pruv)
            };
            println!("{name} / round {}: hand {hand:.4}s, Pruv {pruv:.4}s, Pruv/hand {:.3}", round + 1, pruv / hand);
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
