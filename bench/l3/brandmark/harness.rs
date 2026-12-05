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

macro_rules! row {
    ($lane:ident, $engine:expr, $light:expr, $dark:expr, $label:expr, $size:expr) => {
        format!("{}\t{}\t{}\t{}",
            $lane::engine_code($engine),
            hex($lane::engine_brand($engine, $light, $dark, $size)),
            hex($lane::engine_mark_color($engine)),
            hex($lane::engine_label_html($engine, $light, $dark, $label, $size)))
    };
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let size = fields.next().unwrap().parse::<i64>().unwrap();
        let fields: Vec<String> = fields.map(decode).collect();
        let [engine, light, dark, label] = fields.as_slice() else { panic!("invalid case") };
        println!("{}\t{}", row!(hand, engine, light, dark, label, size),
                           row!(sol, engine, light, dark, label, size));
    }
}

trait Measurement {
    fn sample(&self) -> u64;
    fn checksum(&self) -> u64;
}

impl<T: Text> Measurement for T {
    fn sample(&self) -> u64 {
        let bytes = self.bytes();
        bytes.len() as u64 ^ u64::from(bytes[bytes.len() / 2])
    }

    fn checksum(&self) -> u64 {
        self.bytes().iter().fold(0xcbf29ce484222325, |acc, &b| {
            (acc ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
    }
}

impl Measurement for i64 {
    fn sample(&self) -> u64 { *self as u64 }
    fn checksum(&self) -> u64 { *self as u64 }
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
    let light = "a".repeat(n);
    let mut dark = "a".repeat(n - 1);
    dark.push('b');

    macro_rules! pair {
        ($name:ident, $cell:literal, $iterations:expr, $($arg:expr),+) => {
            perf_pair(concat!(stringify!($name), " ", $cell), rounds, $iterations,
                || hand::$name($(black_box($arg)),+),
                || sol::$name($(black_box($arg)),+));
        };
    }

    pair!(engine_brand, "M", 512, "codex", light.as_str(), dark.as_str(), 13);
    pair!(engine_label_html, "M", 512, "codex", light.as_str(), dark.as_str(), "Codex", 13);
    pair!(engine_mark_color, "tiny", 100_000, "codex");
    pair!(engine_code, "tiny", 100_000, "cursor");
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
