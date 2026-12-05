#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitAsciiWhitespace;
use std::time::Instant;

struct Args<'a>(SplitAsciiWhitespace<'a>);

impl Args<'_> {
    fn num(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.num() != 0
    }

    fn column<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.num()).map(|_| read(self)).collect()
    }
}

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let mut a = Args($args);
        let out = match $op {
            "select" => $lane::select(
                &a.column(Args::num), &a.column(Args::num), &a.column(Args::flag),
                &a.column(Args::num), &a.column(Args::flag), &a.column(Args::num),
                &a.column(Args::flag), &a.column(Args::num), &a.column(Args::num),
                &a.column(Args::flag), &a.column(Args::num), a.num(),
            ),
            "summary" => $lane::summary(&a.column(Args::num), &a.column(Args::num)),
            _ => panic!("unknown operation"),
        };
        assert!(a.0.next().is_none());
        format!("{:?}", out.as_slice())
    }};
}

fn cases(lane: &str) {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut args = line.split_ascii_whitespace();
        let op = args.next().unwrap();
        let out = match lane {
            "hand" => dispatch!(hand, op, args),
            "pruv" => dispatch!(pruv, op, args),
            _ => panic!("unknown lane"),
        };
        println!("{out}");
    }
}

fn time<T>(lane: &str, cell: &str, calls: usize, mut run: impl FnMut() -> T) {
    let start = Instant::now();
    for _ in 0..calls {
        black_box(run());
    }
    println!("{lane} {cell} {}", start.elapsed().as_nanos());
}

fn perf(rounds: usize) {
    for (cell, rows, roots, calls) in [
        ("select_L", 100_000, 1_000, 1),
        ("select_M", 500, 20, 10_000),
    ] {
        let pids: Vec<i64> = (roots..roots + rows).collect();
        let pgids: Vec<i64> = (0..rows).map(|i| i % roots).collect();
        let has_start = vec![true; rows as usize];
        let starts = vec![10_000; rows as usize];
        let leader = vec![true; roots as usize];
        let root_pids: Vec<i64> = (0..roots).collect();
        let has_ended = vec![true; roots as usize];
        let ended_at = vec![11_000; roots as usize];
        let started_at = vec![9_000; roots as usize];
        let owner_running = vec![false; roots as usize];

        macro_rules! measure {
            ($lane:ident) => {
                time(stringify!($lane), cell, calls, || $lane::select(
                    black_box(&pids), black_box(&pgids), black_box(&has_start),
                    black_box(&starts), black_box(&leader), black_box(&root_pids),
                    black_box(&has_ended), black_box(&ended_at), black_box(&started_at),
                    black_box(&owner_running), black_box(&[]), black_box(-1),
                ))
            };
        }

        for round in 0..rounds {
            if round % 2 == 0 {
                measure!(hand);
                measure!(pruv);
            } else {
                measure!(pruv);
                measure!(hand);
            }
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("unknown mode"),
    }
}
