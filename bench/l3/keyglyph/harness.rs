#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

trait Text {
    fn bytes(&self) -> &[u8];
}

impl Text for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}

@SOLGLUE@

fn decode(hex: &str) -> String {
    if hex == "-" { return String::new(); }
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(text: impl Text) -> String {
    let mut out = String::with_capacity(text.bytes().len() * 2);
    for &byte in text.bytes() {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let entry = fields.next().unwrap();
        let mode = fields.next().unwrap();
        let args: Vec<String> = fields.map(decode).collect();
        let mac = mode == "1";
        macro_rules! pair {
            ($entry:ident, $($arg:expr),+) => {
                (hex(hand::$entry($($arg),+)), hex(sol::$entry($($arg),+)))
            };
        }
        let (hand, pruv) = match entry {
            "formatKey" => pair!(format_key, &args[0], mac),
            "formatAccelerator" => {
                let platform = decode(mode);
                pair!(format_accelerator, &args[0], &platform)
            }
            "formatKeys" => pair!(format_keys, &args, mac),
            _ => panic!("unknown entry"),
        };
        println!("{}\t{}", if hand.is_empty() { "-" } else { &hand },
                            if pruv.is_empty() { "-" } else { &pruv });
    }
}

trait Measurement {
    fn sample(&self) -> u64;
    fn checksum(&self) -> u64;
}

impl<T: Text> Measurement for T {
    fn sample(&self) -> u64 {
        let bytes = self.bytes();
        bytes.len() as u64 ^ u64::from(bytes.get(bytes.len() / 2).copied().unwrap_or_default())
    }

    fn checksum(&self) -> u64 {
        self.bytes().iter().fold(0xcbf29ce484222325, |acc, &b| {
            (acc ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
    }
}

fn perf_pair<H: Measurement, P: Measurement>(
    name: &str, rounds: usize, iterations: usize, hand: impl Fn() -> H, pruv: impl Fn() -> P,
) {
    fn measure<T: Measurement>(iterations: usize, call: &impl Fn() -> T) -> (u128, u64) {
        let start = Instant::now();
        let mut sample = 0u64;
        for _ in 0..iterations {
            sample = sample.wrapping_add(black_box(call()).sample());
        }
        (start.elapsed().as_nanos(), sample)
    }

    let hand_checksum = hand().checksum();
    let pruv_checksum = pruv().checksum();
    assert_eq!(hand_checksum, pruv_checksum, "{name} checksum");
    let (mut h, mut p) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        let (a, b) = if round % 2 == 0 {
            (measure(iterations, &hand), measure(iterations, &pruv))
        } else {
            let b = measure(iterations, &pruv);
            (measure(iterations, &hand), b)
        };
        assert_eq!(a.1, b.1, "{name} repeated result");
        h.push(a.0);
        p.push(b.0);
    }
    h.sort_unstable();
    p.sort_unstable();
    let h_ns = h[rounds / 2] as f64 / iterations as f64;
    let p_ns = p[rounds / 2] as f64 / iterations as f64;
    println!("{name:<24} hand {h_ns:>10.2} ns  Pruv {p_ns:>10.2} ns  ratio {:>6.3}  checksum {hand_checksum:016x}",
             p_ns / h_ns);
}

fn perf(rounds: usize, n: usize) {
    let long = "Ctrl+ Alt + x +".repeat(n / 14) + "Return";
    let keys = vec!["CmdOrCtrl+Shift+x".to_owned(); n];
    macro_rules! pair {
        ($entry:ident, $cell:literal, $iterations:expr, $($arg:expr),+) => {
            perf_pair(concat!(stringify!($entry), " ", $cell), rounds, $iterations,
                || hand::$entry($(black_box($arg)),+),
                || sol::$entry($(black_box($arg)),+));
        };
    }
    pair!(format_key, "M mac", 32, long.as_str(), true);
    pair!(format_key, "M non-mac", 32, long.as_str(), false);
    pair!(format_keys, "L", 8, &keys, true);
    pair!(format_accelerator, "tiny", 100_000, "Ctrl+a", "darwin");
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("cases") => cases(),
        Some("perf") => perf(args.next().unwrap().parse().unwrap(),
                             args.next().unwrap().parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
