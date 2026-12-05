#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[allow(unused_unsafe)]

#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::time::Instant;

fn list<T: std::str::FromStr>(word: &str) -> Vec<T>
where T::Err: std::fmt::Debug {
    if word == "-" { return Vec::new(); }
    word.split(',').map(|x| x.parse().unwrap()).collect()
}

fn show<T: ToString>(values: &[T]) -> String {
    if values.is_empty() { return "-".into(); }
    values.iter().map(T::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! run_case {
    ($module:ident, $op:expr, $words:expr) => {{
        let words = $words;
        match $op {
            "constants" => show(&[
                $module::compare_w(), $module::compare_h(), $module::cell_diff(), $module::cell_count(),
                $module::candidate_gap_ms(), $module::interval_ms(), $module::candidate_pool() as i64,
                $module::scene_slices(), $module::clip_frames() as i64,
            ]),
            "trim" => {
                let mut ms = list(words.next().unwrap());
                let mut score = list(words.next().unwrap());
                let mut kind = list(words.next().unwrap());
                let mut remaining: Vec<_> = (0..ms.len()).collect();
                let mut drops = Vec::new();
                loop {
                    let drop = $module::trim_plan(&ms, &score, &kind);
                    if drop == -1 { break; }
                    let drop = usize::try_from(drop).unwrap();
                    drops.push(remaining.remove(drop));
                    ms.remove(drop);
                    score.remove(drop);
                    kind.remove(drop);
                }
                show(&drops)
            }
            "select" => {
                let ms = list(words.next().unwrap());
                let score = list(words.next().unwrap());
                let kind = list(words.next().unwrap());
                let dur = words.next().unwrap().parse().unwrap();
                let picked = $module::select_plan(&ms, &score, &kind, dur);
                show(picked.as_slice())
            }
            "poster" => {
                let score = list(words.next().unwrap());
                let kind = list(words.next().unwrap());
                $module::poster_pick(&score, &kind).to_string()
            }
            "candidate" => {
                let score = words.next().unwrap().parse().unwrap();
                let ms = words.next().unwrap().parse().unwrap();
                let last = words.next().unwrap().parse().unwrap();
                let kind = $module::candidate_kind(score, ms, last);
                show(&[kind, $module::candidate_score(kind, score)])
            }
            "score" => {
                let data = list(words.next().unwrap());
                let previous = list(words.next().unwrap());
                let has_previous = words.next().unwrap() == "1";
                let mut current = vec![255; previous.len()];
                let score = $module::frame_score(&data, &previous, &mut current, has_previous);
                format!("{score} {}", show(&current))
            }
            _ => panic!("unknown operation"),
        }
    }};
}

fn cases(lane: &str) {
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let op = words.next().unwrap();
        let answer = match lane {
            "hand" => run_case!(hand, op, &mut words),
            "pruv" => run_case!(pruv, op, &mut words),
            _ => panic!("unknown lane"),
        };
        assert!(words.next().is_none());
        writeln!(stdout, "{answer}").unwrap();
    }
}

fn measure<T>(mut run: impl FnMut() -> T, calls: u128) -> u128 {
    let start = Instant::now();
    for _ in 0..calls { black_box(run()); }
    start.elapsed().as_nanos() / calls
}

fn perf(rounds: usize) {
    let ms: Vec<i64> = (0..24).map(|i| (i * 7 % 24) * 230).collect();
    let score: Vec<i64> = (0..24).map(|i| i * 41 % 83).collect();
    let mut kind = vec![1; 24];
    kind[0] = 0;
    kind[23] = 3;
    let n = 96 * 54;
    let data: Vec<u8> = (0..4 * n).map(|i| (i * 79) as u8).collect();
    let previous: Vec<u8> = (0..n).map(|i| (i * 37) as u8).collect();
    let mut current = vec![0; n];

    macro_rules! select {
        ($module:ident) => {
            measure(|| $module::select_plan(black_box(&ms), black_box(&score), black_box(&kind), black_box(5520)), 10_000)
        };
    }
    macro_rules! score {
        ($module:ident) => {
            measure(|| $module::frame_score(black_box(&data), black_box(&previous), black_box(&mut current), black_box(true)), 1000)
        };
    }
    for round in 0..rounds {
        for order in 0..2 {
            let (lane, select_ns, score_ns) = if (round + order) % 2 == 0 {
                ("hand", select!(hand), score!(hand))
            } else {
                ("pruv", select!(pruv), score!(pruv))
            };
            println!("select_plan M round {} {lane}: {select_ns} ns/call", round + 1);
            println!("frame_score L round {} {lane}: {score_ns} ns/call", round + 1);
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
