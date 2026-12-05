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
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(out: &mut impl Write, value: &[u8]) {
    if value.is_empty() { write!(out, "-").unwrap(); }
    for byte in value { write!(out, "{byte:02x}").unwrap(); }
}

macro_rules! pair {
    ($name:ident($($arg:expr),*)) => {
        (hand::$name($($arg),*), pruv::$name($($arg),*))
    };
}

trait OutputBytes {
    fn output_bytes(&self) -> &[u8];
}

impl OutputBytes for String {
    fn output_bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(pruv_llvm)]
impl OutputBytes for pruv::pruv_owned::PruvOwned<u8> {
    fn output_bytes(&self) -> &[u8] { self.as_slice() }
}

fn cases() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let op = words.next().unwrap();
        let text = decode(words.next().unwrap());
        let (hand, pruv) = match op {
            "strip" => pair!(strip_decoration(&text)),
            "trim" => pair!(trim_utf16_tail(&text)),
            "bound" => {
                let piece = decode(words.next().unwrap());
                pair!(bounded_tail(&text, &piece))
            }
            "lines" => {
                let count = words.next().unwrap().parse().unwrap();
                pair!(last_lines(&text, count))
            }
            "sanitize" => pair!(sanitize_display(&text)),
            _ => panic!("Unknown operation {op}"),
        };
        assert!(words.next().is_none());
        encode(&mut out, hand.output_bytes());
        write!(&mut out, "|").unwrap();
        encode(&mut out, pruv.output_bytes());
        writeln!(&mut out).unwrap();
    }
}

fn measure<H: OutputBytes, P: OutputBytes>(
    cell: &str, rounds: usize, calls: usize, hand: impl Fn() -> H, pruv: impl Fn() -> P,
) {
    fn sample<T>(calls: usize, f: &impl Fn() -> T) -> u128 {
        let start = Instant::now();
        for _ in 0..calls { black_box(f()); }
        start.elapsed().as_nanos()
    }
    assert_eq!(hand().output_bytes(), pruv().output_bytes());
    let (mut h, mut p) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        let (hs, ps) = if round % 2 == 0 {
            (sample(calls, &hand), sample(calls, &pruv))
        } else {
            let ps = sample(calls, &pruv);
            (sample(calls, &hand), ps)
        };
        h.push(hs);
        p.push(ps);
    }
    h.sort_unstable();
    p.sort_unstable();
    println!("{cell}: hand {:.1} ns/call, Pruv {:.1} ns/call",
        h[rounds / 2] as f64 / calls as f64, p[rounds / 2] as f64 / calls as f64);
}

fn perf(cell: &str, rounds: usize, calls: usize) {
    match cell {
        "sanitize_display" => {
            let text = "\x1b[32m✓ progress 한🙂\r\x1b]title\x07\n🚀 done\n".repeat(256);
            measure(cell, rounds, calls,
                || hand::sanitize_display(black_box(&text)),
                || pruv::sanitize_display(black_box(&text)));
        }
        "trim_utf16_tail" => {
            let text = "progress 한🙂\n".repeat(16_384);
            measure(cell, rounds, calls,
                || hand::trim_utf16_tail(black_box(&text)),
                || pruv::trim_utf16_tail(black_box(&text)));
        }
        "last_lines" => {
            let text = "progress 한🙂\n".repeat(16_384) + &"\n".repeat(4096);
            measure(cell, rounds, calls,
                || hand::last_lines(black_box(&text), black_box(8)),
                || pruv::last_lines(black_box(&text), black_box(8)));
        }
        _ => panic!("Unknown perf cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(&args[2], args[3].parse().unwrap(), args[4].parse().unwrap()),
        other => panic!("Unknown mode {other}"),
    }
}
