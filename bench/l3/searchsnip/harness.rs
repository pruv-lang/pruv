#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

#[cfg(llvm)]
type PruvOutput = pruv::pruv_owned::PruvOwned<u8>;
#[cfg(not(llvm))]
type PruvOutput = String;

fn output_bytes(s: &PruvOutput) -> &[u8] {
    #[cfg(llvm)]
    { s.as_slice() }
    #[cfg(not(llvm))]
    { s.as_bytes() }
}

fn hex(s: &[u8]) -> String {
    let mut out = String::new();
    for byte in s { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn scan(bytes: &[u8], tag_end: fn(&[u8], usize, usize) -> usize,
        open_tail: fn(&[u8], usize, usize) -> usize) -> String {
    let mut tokens = String::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let end = tag_end(bytes, i, bytes.len());
            if end > i {
                write!(tokens, "{i}:{end},").unwrap();
                i = end;
                continue;
            }
        }
        i += 1;
    }
    write!(tokens, "/{}", open_tail(bytes, 0, bytes.len())).unwrap();
    tokens
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let op = fields.next().unwrap();
        let wire = fields.next().unwrap();
        let bytes: Vec<_> = if wire == "-" {
            Vec::new()
        } else {
            (0..wire.len()).step_by(2)
                .map(|i| u8::from_str_radix(&wire[i..i + 2], 16).unwrap()).collect()
        };
        let (h, p) = if op == "scan" {
            (scan(&bytes, hand::tag_end, hand::open_tail), scan(&bytes, pruv::tag_end, pruv::open_tail))
        } else {
            assert_eq!(op, "snippet");
            let value = std::str::from_utf8(&bytes).unwrap();
            let start = fields.next().unwrap().parse().unwrap();
            let end = fields.next().unwrap().parse().unwrap();
            (hex(hand::snippet(value, start, end).as_bytes()),
                hex(output_bytes(&pruv::snippet(value, start, end))))
        };
        assert!(fields.next().is_none());
        println!("{h}|{p}");
    }
}

fn sample<T>(round_calls: usize, f: impl Fn() -> T) -> u128 {
    let start = Instant::now();
    for _ in 0..round_calls { black_box(f()); }
    start.elapsed().as_nanos()
}

fn perf(cell: &str, rounds: usize) {
    let side = match cell {
        "M" => "검색 결과 문맥과 일치한 단어를 표시합니다. ".repeat(52),
        "L" => "<invoke name='검색'>한글😀</invoke><a/> ".repeat(32),
        _ => panic!("unknown cell {cell}"),
    };
    let value = format!("{side}hit{side}");
    let start = side.len();
    let end = start + 3;
    let h = || hand::snippet(black_box(&value), black_box(start), black_box(end));
    let p = || pruv::snippet(black_box(&value), black_box(start), black_box(end));
    assert_eq!(h().as_bytes(), output_bytes(&p()));
    let calls = 1000;
    let mut hand_times = Vec::new();
    let mut pruv_times = Vec::new();
    for round in 0..rounds {
        let (a, b) = if round % 2 == 0 {
            (sample(calls, h), sample(calls, p))
        } else {
            let b = sample(calls, p);
            (sample(calls, h), b)
        };
        hand_times.push(a);
        pruv_times.push(b);
    }
    hand_times.sort_unstable();
    pruv_times.sort_unstable();
    println!("smoke snippet {cell}: hand {:.1} ns/call, Pruv {:.1} ns/call",
        hand_times[rounds / 2] as f64 / calls as f64,
        pruv_times[rounds / 2] as f64 / calls as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(&args[2], args[3].parse().unwrap()),
        other => panic!("unknown mode {other}"),
    }
}
