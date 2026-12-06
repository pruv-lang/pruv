use std::io::{self, Read};
#[cfg(not(hand_only))]
use std::{hint::black_box, time::{Duration, Instant}};

#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod solution;
#[path = "@HAND@"]
mod hand;
#[cfg(hand_only)]
use hand as solution;

fn decode(token: &str) -> String {
    if token == "-" { return String::new(); }
    assert_eq!(token.len() % 2, 0);
    let bytes = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn cases() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    for line in input.lines() {
        let mut tokens = line.split_ascii_whitespace();
        let n: usize = tokens.next().unwrap().parse().unwrap();
        let query = decode(tokens.next().unwrap());
        let mut names = Vec::with_capacity(n);
        let mut paths = Vec::with_capacity(n);
        let mut units = Vec::with_capacity(n);
        let mut rank = Vec::with_capacity(n);
        let mut modified = Vec::with_capacity(n);
        let mut order = Vec::with_capacity(n);
        for _ in 0..n {
            names.push(decode(tokens.next().unwrap()));
            paths.push(decode(tokens.next().unwrap()));
            units.push(tokens.next().unwrap().parse().unwrap());
            rank.push(tokens.next().unwrap().parse().unwrap());
            modified.push(tokens.next().unwrap().parse().unwrap());
            order.push(tokens.next().unwrap().parse().unwrap());
        }
        assert!(tokens.next().is_none());
        println!("{:?}", [
            solution::pick_candidates(&names, &paths, &units, &rank, &query).as_slice(),
            solution::finish_search(&order).as_slice(),
            solution::finish_recent(&modified, &rank).as_slice(),
            solution::answer_from_index(&names, &paths, &units, &modified, &rank, &query).as_slice(),
        ]);
    }
}

#[cfg(not(hand_only))]
fn time<T>(calls: usize, mut call: impl FnMut() -> T) -> Duration {
    let start = Instant::now();
    for _ in 0..calls {
        black_box(call());
    }
    start.elapsed()
}

#[cfg(not(hand_only))]
fn perf(cell: &str, rounds: usize, calls: usize) {
    let n = match cell {
        "pick-M" => 1_000,
        "pick-L" | "recent-L" => 20_000,
        _ => panic!("unknown cell: {cell}"),
    };
    let names: Vec<_> = (0..n).map(|i| format!("report-{:05}.txt", i)).collect();
    let paths: Vec<_> = (0..n).map(|i| format!("{}/{:02}/{}",
        if i % 4 == 0 { "archive" } else { "work" }, i % 97, names[i])).collect();
    let units: Vec<_> = paths.iter().map(|s| s.len() as i64).collect();
    let mut by_path: Vec<_> = (0..n).collect();
    by_path.sort_by_key(|&i| &paths[i]);
    let mut rank = vec![0; n];
    for (k, i) in by_path.into_iter().enumerate() { rank[i] = k as i64; }
    let modified: Vec<_> = (0..n as i64).map(|i| (i * 719) % 4111).collect();
    let hand = || if cell == "recent-L" {
        hand::finish_recent(black_box(&modified), black_box(&rank))
    } else {
        hand::pick_candidates(black_box(&names), black_box(&paths), black_box(&units), black_box(&rank), black_box("work report"))
    };
    let pruv = || if cell == "recent-L" {
        solution::finish_recent(black_box(&modified), black_box(&rank))
    } else {
        solution::pick_candidates(black_box(&names), black_box(&paths), black_box(&units), black_box(&rank), black_box("work report"))
    };
    assert_eq!(hand().as_slice(), pruv().as_slice());
    let mut hand_times = Vec::with_capacity(rounds);
    let mut pruv_times = Vec::with_capacity(rounds);
    for round in 0..rounds {
        if round % 2 == 0 {
            hand_times.push(time(calls, hand));
            pruv_times.push(time(calls, pruv));
        } else {
            pruv_times.push(time(calls, pruv));
            hand_times.push(time(calls, hand));
        }
    }
    hand_times.sort_unstable();
    pruv_times.sort_unstable();
    let hand_ms = hand_times[rounds / 2].as_secs_f64() * 1000.0 / calls as f64;
    let pruv_ms = pruv_times[rounds / 2].as_secs_f64() * 1000.0 / calls as f64;
    println!("{cell} ({n} files): hand {hand_ms:.3} ms, Pruv {pruv_ms:.3} ms, Pruv/hand {:.2}x", pruv_ms / hand_ms);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        #[cfg(not(hand_only))]
        "perf" => perf(&args[2], args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("unknown mode"),
    }
}
