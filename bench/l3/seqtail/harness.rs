#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::time::Instant;

fn decode(word: &str) -> String {
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(text: &[u8]) -> String {
    use std::fmt::Write;
    if text.is_empty() { return "-".into(); }
    let mut out = String::with_capacity(2 * text.len());
    for byte in text {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn cases(lane: &str) {
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let op = words.next().unwrap();
        let first = decode(words.next().unwrap());
        let answer = match (op, lane) {
            ("last", "hand") => hand::last_introducer(&first).to_string(),
            ("last", "pruv") => pruv::last_introducer(&first).to_string(),
            ("done", "hand") => u8::from(hand::sequence_done(&first)).to_string(),
            ("done", "pruv") => u8::from(pruv::sequence_done(&first)).to_string(),
            ("tail", "hand") => hex(hand::next_tail(&first, &decode(words.next().unwrap())).as_bytes()),
            #[cfg(not(llvm_backend))]
            ("tail", "pruv") => hex(pruv::next_tail(&first, &decode(words.next().unwrap())).as_bytes()),
            #[cfg(llvm_backend)]
            ("tail", "pruv") => hex(pruv::next_tail(&first, &decode(words.next().unwrap())).as_slice()),
            _ => panic!("unknown operation or lane"),
        };
        assert!(words.next().is_none());
        writeln!(stdout, "{answer}").unwrap();
    }
}

fn measure<T>(run: impl Fn(&str, &str) -> T, previous: &str, data: &str, calls: u128) -> u128 {
    let start = Instant::now();
    for _ in 0..calls {
        black_box(run(black_box(previous), black_box(data)));
    }
    start.elapsed().as_nanos() / calls
}

fn perf(rounds: usize) {
    let medium = "ordinary text ".repeat(72) + "\x1b]0;unfinished";
    let long = "한😀".repeat(16_384);
    for (cell, previous, data, calls) in [
        ("M", "", medium.as_str(), 10_000),
        ("L", "", long.as_str(), 200),
        ("L+previous", "\x1b]", long.as_str(), 200),
    ] {
        for round in 0..rounds {
            for order in 0..2 {
                let (lane, ns) = if (round + order) % 2 == 0 {
                    ("hand", measure(hand::next_tail, previous, data, calls))
                } else {
                    ("pruv", measure(pruv::next_tail, previous, data, calls))
                };
                println!("next_tail {cell} round {} {lane}: {ns} ns/call", round + 1);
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
