#![allow(dead_code)]

#[path = "@HAND@"] mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"] mod sol;
#[cfg(hand_only)]
use hand as sol;

#[cfg(not(hand_only))]
use std::{hint::black_box, time::Instant};

fn decode(token: &str) -> String {
    let hex = token.strip_prefix('x').unwrap();
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn ids<'a>(tokens: &mut impl Iterator<Item = &'a str>) -> Vec<String> {
    let n: usize = tokens.next().unwrap().parse().unwrap();
    (0..n).map(|_| decode(tokens.next().unwrap())).collect()
}

fn show(picks: &[i64]) -> String {
    picks.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn case(line: &str) -> (String, String) {
    let mut tokens = line.split_whitespace();
    match tokens.next().unwrap() {
        "L" => {
            let ok = tokens.next().unwrap() == "1";
            let array = tokens.next().unwrap() == "1";
            let kinds: Vec<i64> = tokens.map(|t| t.parse().unwrap()).collect();
            (hand::legacy_null_sha(ok, array, &kinds).to_string(),
             sol::legacy_null_sha(ok, array, &kinds).to_string())
        }
        "F" => {
            let id = decode(tokens.next().unwrap());
            let batch = ids(&mut tokens);
            let spec = ids(&mut tokens);
            let pending = ids(&mut tokens);
            (show(hand::find_attachment(&batch, &spec, &pending, &id).as_slice()),
             show(sol::find_attachment(&batch, &spec, &pending, &id).as_slice()))
        }
        "S" => {
            let has_batch = tokens.next().unwrap() == "1";
            let spec = tokens.next().unwrap().parse().unwrap();
            let pending = tokens.next().unwrap().parse().unwrap();
            let batch = ids(&mut tokens);
            (show(hand::source(has_batch, &batch, spec, pending).as_slice()),
             show(sol::source(has_batch, &batch, spec, pending).as_slice()))
        }
        op => panic!("unknown operation: {op}"),
    }
}

#[cfg(not(hand_only))]
fn smoke<H, P>(label: &str, rounds: usize, hand: impl Fn() -> H, pruv: impl Fn() -> P) {
    let run_hand = || drop(black_box(hand()));
    let run_pruv = || drop(black_box(pruv()));
    let lanes: [&dyn Fn(); 2] = [&run_hand, &run_pruv];
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    for round in 0..rounds {
        for offset in 0..2 {
            let i = (round + offset) % 2;
            let start = Instant::now();
            lanes[i]();
            times[i].push(start.elapsed().as_nanos());
        }
    }
    for time in &mut times { time.sort_unstable(); }
    let [h, p] = times.map(|t| t[rounds / 2]);
    println!("{label} smoke: hand {h} ns, Pruv {p} ns, ratio {:.3}", p as f64 / h.max(1) as f64);
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let batch: Vec<String> = (0..100_000).map(|i| format!("id-{}", i % 25_000)).collect();
    let miss = batch[..10_000].to_vec();
    let empty = Vec::new();
    let kinds = vec![0; 10_000];
    assert_eq!(hand::source(true, &batch, 0, 0).as_slice(), sol::source(true, &batch, 0, 0).as_slice());
    assert!(hand::find_attachment(&empty, &miss, &empty, "absent").is_empty());
    assert!(sol::find_attachment(&empty, &miss, &empty, "absent").as_slice().is_empty());
    assert!(!hand::legacy_null_sha(true, true, &kinds));
    assert!(!sol::legacy_null_sha(true, true, &kinds));
    smoke("source L (100000)", rounds,
          || hand::source(true, black_box(&batch), 0, 0),
          || sol::source(true, black_box(&batch), 0, 0));
    smoke("find_attachment M (10000, miss)", rounds,
          || hand::find_attachment(&empty, black_box(&miss), &empty, black_box("absent")),
          || sol::find_attachment(&empty, black_box(&miss), &empty, black_box("absent")));
    smoke("legacy_null_sha M (10000)", rounds,
          || hand::legacy_null_sha(true, true, black_box(&kinds)),
          || sol::legacy_null_sha(true, true, black_box(&kinds)));
}

fn main() {
    use std::io::BufRead;
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("cases") => {
            for line in std::io::stdin().lock().lines() {
                let (h, p) = case(&line.unwrap());
                println!("{h}|{p}");
            }
        }
        #[cfg(not(hand_only))]
        Some("perf") => perf(args.next().unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | perf <rounds>"),
    }
}
