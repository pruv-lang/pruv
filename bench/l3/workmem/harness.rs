#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn integers(word: &str) -> Vec<i64> {
    if word == "_" { return Vec::new(); }
    word.split(',').map(|s| s.parse().unwrap()).collect()
}

fn text(word: &str) -> String {
    let bytes = (1..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i+2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! eval {
    ($m:ident, $words:expr) => {{
        let mut w = $words;
        let kind = w.next().unwrap();
        macro_rules! n { () => { w.next().unwrap().parse::<i64>().unwrap() } }
        macro_rules! b { () => { n!() != 0 } }
        macro_rules! t { () => { text(w.next().unwrap()) } }
        macro_rules! a { () => { integers(w.next().unwrap()) } }
        let out: Vec<i64> = match kind {
            "paste_limit" => vec![$m::paste_limit()],
            "candidate_limit" => vec![$m::candidate_limit()],
            "item_limit" => vec![$m::item_limit()],
            "paste_over" => vec![$m::paste_over(&t!()) as i64],
            "paste_keep" => vec![$m::paste_keep(n!())],
            "has_link" => vec![$m::has_link(&t!()) as i64],
            "notes_code" => vec![$m::notes_code(&t!(), b!(), b!())],
            "usage_code" => vec![$m::usage_code(n!(), b!(), b!(), b!(), b!(), n!(), n!(), b!())],
            "candidate_already" => vec![$m::candidate_already(b!(), b!(), b!()) as i64],
            "candidate_state" => vec![$m::candidate_state(b!(), n!(), n!())],
            "candidate_group" => vec![$m::candidate_group(b!(), n!())],
            "dedup_pick" => {
                let tools = a!();
                let word = w.next().unwrap();
                let texts: Vec<String> = if word == "_" { Vec::new() }
                    else { word.split(',').map(text).collect() };
                let reads: Vec<bool> = a!().into_iter().map(|n| n != 0).collect();
                let ends = a!();
                $m::dedup_pick(&tools, &texts, &reads, &ends, n!()).as_slice().to_vec()
            }
            "page" => $m::page(n!(), n!()).as_slice().to_vec(),
            "summary_counts" => {
                let tools = a!();
                let states = a!();
                let groups = a!();
                $m::summary_counts(&tools, &states, &groups, n!(), n!()).as_slice().to_vec()
            }
            "apply_gate" => vec![$m::apply_gate(b!(), b!(), b!(), b!())],
            "pre_verdict" => vec![$m::pre_verdict(b!(), b!(), b!(), n!(), b!(), b!(), b!(), b!())],
            "store_verdict" => vec![$m::store_verdict(b!(), b!(), b!(), b!(), n!())],
            "apply_finish" => vec![$m::apply_finish(b!(), b!(), n!())],
            _ => panic!("unknown case {kind}"),
        };
        assert!(w.next().is_none(), "extra case fields");
        out
    }};
}

macro_rules! timed {
    ($m:ident, $cell:expr, $tools:expr, $texts:expr, $reads:expr, $ends:expr) => {{
        let start = Instant::now();
        let checksum = match $cell {
            "dedup_pick L" => $m::dedup_pick(black_box($tools), black_box($texts),
                black_box($reads), black_box($ends), black_box(200)).as_slice().iter().copied().sum(),
            "has_link L" => {
                let samples = ["note", "HTTPS://x", "http:// ", "prefix http://é"];
                let mut sum = 0;
                for i in 0..1_000_000 {
                    sum += $m::has_link(black_box(samples[i % samples.len()])) as i64;
                }
                sum
            }
            "apply_verdict M" => {
                let mut sum = 0;
                for i in 0..1_000_000 {
                    let bits = black_box(i % 256);
                    sum += $m::pre_verdict(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0,
                        499 + (bits % 3), bits & 8 != 0, bits & 16 != 0, bits & 32 != 0, bits & 64 != 0);
                }
                sum
            }
            _ => unreachable!(),
        };
        (start.elapsed().as_nanos(), black_box(checksum))
    }};
}

fn perf(rounds: usize) {
    let tools = [0, 1, 0, 5];
    let reads = [false, true, true, false];
    let ends = [25000, 50000, 75000, 100000];
    let texts: Vec<String> = (0..100000).map(|i| format!("memory {}", i % 1024)).collect();
    for cell in ["dedup_pick L", "has_link L", "apply_verdict M"] {
        for round in 0..rounds {
            let hand_run = || timed!(hand, cell, &tools, &texts, &reads, &ends);
            let pruv_run = || timed!(sol, cell, &tools, &texts, &reads, &ends);
            let (h, p) = if round % 2 == 0 { (hand_run(), pruv_run()) }
                else { let p = pruv_run(); (hand_run(), p) };
            assert_eq!(h.1, p.1);
            println!("smoke {cell} round {} hand={}ns pruv={}ns ratio={:.3}",
                round + 1, h.0, p.0, p.0 as f64 / h.0 as f64);
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                let h = eval!(hand, line.split_ascii_whitespace());
                let p = eval!(sol, line.split_ascii_whitespace());
                println!("{h:?}\t{p:?}");
            }
        }
        Some("perf") => perf(args.next().unwrap().parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
