#![allow(dead_code, unused_imports)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn decode_id(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    let bytes = (0..word.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let target = decode_id(words.next().unwrap());
        let n: usize = words.next().unwrap().parse().unwrap();
        let mut ids = Vec::with_capacity(n);
        let mut statuses = Vec::with_capacity(n);
        let mut copied = Vec::with_capacity(n);
        let mut codes = Vec::with_capacity(n);
        for _ in 0..n {
            ids.push(decode_id(words.next().unwrap()));
            statuses.push(words.next().unwrap().parse().unwrap());
            copied.push(match words.next().unwrap() {
                "0" => false,
                "1" => true,
                other => panic!("invalid copied flag {other}"),
            });
            codes.push(words.next().unwrap().parse().unwrap());
        }
        assert!(words.next().is_none());
        println!(
            "{},{},{}|{},{},{}",
            hand::latest_plan(&statuses),
            hand::plan_problem(&ids, &statuses, &copied, &target),
            hand::previous_language(&codes),
            sol::latest_plan(&statuses),
            sol::plan_problem(&ids, &statuses, &copied, &target),
            sol::previous_language(&codes),
        );
    }
}

fn timed(rounds: usize, cell: &str, reps: usize, hand: impl Fn(), pruv: impl Fn()) {
    for round in 0..rounds {
        for pruv_lane in [round % 2 == 1, round % 2 == 0] {
            let start = Instant::now();
            let lane = if pruv_lane {
                for _ in 0..reps {
                    pruv();
                }
                "pruv"
            } else {
                for _ in 0..reps {
                    hand();
                }
                "hand"
            };
            println!("{lane} {cell} {}", start.elapsed().as_nanos());
        }
    }
}

fn perf(rounds: usize) {
    for (cell, n, first, latest, reps) in [
        ("plan_problem-L", 100_000, 2, 99_996, 50),
        ("plan_problem-L-long-scans", 100_000, 50_000, 50_003, 50),
        ("plan_problem-M", 8, 3, 5, 1_000_000),
    ] {
        let mut ids = vec!["other".to_owned(); n];
        let mut statuses = vec![-1; n];
        for i in [first, latest] {
            ids[i] = "target".to_owned();
            statuses[i] = 0;
        }
        let copied = vec![false; n];
        timed(rounds, cell, reps, || {
            black_box(hand::plan_problem(black_box(&ids), black_box(&statuses),
                black_box(&copied), black_box("target")));
        }, || {
            black_box(sol::plan_problem(black_box(&ids), black_box(&statuses),
                black_box(&copied), black_box("target")));
        });
    }
    for (cell, n, reps) in [
        ("previous_language-L", 100_000, 50),
        ("previous_language-M", 8, 1_000_000),
    ] {
        let mut codes = vec![-1; n];
        codes[2] = 1;
        timed(rounds, cell, reps, || {
            black_box(hand::previous_language(black_box(&codes)));
        }, || {
            black_box(sol::previous_language(black_box(&codes)));
        });
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("cases") => cases(),
        Some("perf") => perf(args.next().unwrap().parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
