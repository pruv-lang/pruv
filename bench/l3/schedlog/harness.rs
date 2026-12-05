#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn int(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn bit(&mut self) -> bool { self.int() == 1 }

    fn ints(&mut self) -> Vec<i64> {
        (0..self.int()).map(|_| self.int()).collect()
    }

    fn keys(&mut self) -> (String, Vec<i64>) {
        let word = self.0.next().unwrap();
        let bytes = if word == "-" {
            Vec::new()
        } else {
            (0..word.len()).step_by(2)
                .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
                .collect()
        };
        (String::from_utf8(bytes).unwrap(), self.ints())
    }
}

fn show(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(" ")
}

macro_rules! columns {
    ($name:ident($($arg:expr),* $(,)?)) => {{
        let h = hand::$name($($arg),*);
        let p = pruv::$name($($arg),*);
        (show(h.as_slice()), show(p.as_slice()))
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut input = Input(line.split_whitespace());
        let op = input.0.next().unwrap();
        let (h, p) = match op {
            "first" | "more" => {
                let (old, old_ends) = input.keys();
                let (new, new_ends) = input.keys();
                if op == "first" {
                    let (old_next, old_has) = (input.int(), input.bit());
                    let (new_next, new_has) = (input.int(), input.bit());
                    columns!(merge_first_plan(&old, &old_ends, &new, &new_ends,
                        old_next, old_has, new_next, new_has))
                } else {
                    let (new_next, new_has) = (input.int(), input.bit());
                    columns!(merge_more_plan(&old, &old_ends, &new, &new_ends,
                        new_next, new_has))
                }
            }
            "visible" => {
                let (only, rn, re) = (input.bit(), input.bit(), input.bit());
                let runs = input.ints();
                let (en, ee) = (input.bit(), input.bit());
                let effects = input.ints();
                let local: Vec<_> = (0..effects.len()).map(|_| input.bit()).collect();
                let unknown: Vec<_> = (0..effects.len()).map(|_| input.bit()).collect();
                columns!(visible_rows(only, &runs, rn, re, &effects, &local, &unknown, en, ee))
            }
            other => panic!("unknown operation {other}"),
        };
        assert!(input.0.next().is_none());
        println!("{h}|{p}");
    }
}

fn sample<T>(calls: usize, f: &impl Fn() -> T) -> u128 {
    let start = Instant::now();
    for _ in 0..calls {
        black_box(f());
    }
    start.elapsed().as_nanos()
}

fn measure<H, P>(cell: &str, n: usize, rounds: usize, calls: usize, h: impl Fn() -> H, p: impl Fn() -> P) {
    let mut hand = Vec::new();
    let mut pruv = Vec::new();
    for round in 0..rounds {
        if round % 2 == 0 {
            hand.push(sample(calls, &h));
            pruv.push(sample(calls, &p));
        } else {
            pruv.push(sample(calls, &p));
            hand.push(sample(calls, &h));
        }
    }
    hand.sort_unstable();
    pruv.sort_unstable();
    let hand_ns = hand[rounds / 2].max(1) as f64;
    let pruv_ns = pruv[rounds / 2].max(1) as f64;
    println!("{cell} {n}+{n} smoke only, loaded: hand {:.1} ns/call, Pruv {:.1} ns/call, {:.3}x",
        hand_ns / calls as f64, pruv_ns / calls as f64, pruv_ns / hand_ns);
}

fn joined(range: std::ops::Range<usize>) -> (String, Vec<i64>) {
    let mut text = String::new();
    let mut ends = Vec::new();
    for i in range {
        text.push_str(&format!("run-{i}"));
        ends.push(text.len() as i64);
    }
    (text, ends)
}

fn perf(n: usize, rounds: usize, calls: usize) {
    let (old, oe) = joined(0..n);
    let (new, ne) = joined(n / 2..n + n / 2);
    macro_rules! first {
        ($module:ident) => {
            $module::merge_first_plan(black_box(&old), &oe, &new, &ne, 200, true, 100, true)
        };
    }
    assert_eq!(first!(hand).as_slice(), first!(pruv).as_slice());
    measure("merge_first", n, rounds, calls, || first!(hand), || first!(pruv));

    let runs: Vec<_> = (0..n).map(|i| ((n - i) * 2) as i64).collect();
    let effects: Vec<_> = (0..n).map(|i| ((n - i) * 2 / 3 * 3) as i64).collect();
    let local: Vec<_> = (0..n).map(|i| i % 3 == 0).collect();
    let unknown: Vec<_> = (0..n).map(|i| i % 5 == 0).collect();
    macro_rules! visible {
        ($module:ident) => {
            $module::visible_rows(false, black_box(&runs), true, false,
                &effects, &local, &unknown, true, false)
        };
    }
    assert_eq!(visible!(hand).as_slice(), visible!(pruv).as_slice());
    measure("visible_rows", n, rounds, calls, || visible!(hand), || visible!(pruv));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        other => panic!("unknown mode {other}"),
    }
}
