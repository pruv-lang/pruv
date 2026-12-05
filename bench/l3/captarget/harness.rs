#![allow(dead_code, unused_variables)]

#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::fmt::Debug;
use std::fs::File;
use std::hint::black_box;
use std::io::{Read, Seek, SeekFrom};
use std::str::FromStr;
use std::time::Instant;

const RGBA: usize = 1560 * 920 * 4;

macro_rules! lane {
    ($hand:expr, $entry:ident ($($arg:expr),* $(,)?)) => {{
        if $hand { hand::$entry($($arg),*) } else { sol::$entry($($arg),*) }
    }};
}

fn number<T: FromStr>(value: &str) -> T where T::Err: Debug { value.parse().unwrap() }

fn text(hex: &str) -> String {
    let hex = hex.strip_prefix('x').unwrap();
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn list<T>(value: &str, decode: impl FnMut(&str) -> T) -> Vec<T> {
    if value == "-" { Vec::new() } else { value.split(',').map(decode).collect() }
}

fn difference<T: Debug + PartialEq>(want: T, got: T) -> Option<String> {
    (want != got).then(|| format!("expected {want:?}, got {got:?}"))
}

fn cases(hand: bool, wire: &str, pixels: &str) -> bool {
    let mut pixels = File::open(pixels).unwrap();
    let mut expected = vec![0u8; RGBA];
    let mut data = vec![91u8; RGBA];
    let mut failures = 0;
    let mut count = 0;
    for (index, line) in std::fs::read_to_string(wire).unwrap().lines().enumerate() {
        count += 1;
        let w: Vec<_> = line.split(' ').collect();
        let diff = match w[0] {
            "R" => {
                let [bx, by, bw, bh, wx, wy, ww, wh] =
                    <[i64; 8]>::try_from(list(&w[1..9].join(","), number)).unwrap();
                let want: Vec<i64> = list(w[9], number);
                if hand {
                    difference(want.as_slice(), hand::reserved_strips(bx, by, bw, bh, wx, wy, ww, wh).as_slice())
                } else {
                    difference(want.as_slice(), sol::reserved_strips(bx, by, bw, bh, wx, wy, ww, wh).as_slice())
                }
            }
            "P" => {
                let got = lane!(hand, parse_target(w[1] == "1", number(w[2]), &list(w[3], text),
                    number(w[4]), &text(w[5]), number(w[6]), &text(w[7]), number(w[8]), &text(w[9]),
                    number(w[10]), &list(w[11], text), w[12] == "1"));
                difference(number(w[13]), got)
            }
            "W" => difference(number(w[2]), lane!(hand, text_width(&text(w[1])))),
            "L" => {
                let labels = list(w[1], text);
                let numbers = list(w[2], number);
                let want: Vec<i64> = list(w[3], number);
                if hand {
                    difference(want.as_slice(), hand::sheet_layout(&labels, &numbers).as_slice())
                } else {
                    difference(want.as_slice(), sol::sheet_layout(&labels, &numbers).as_slice())
                }
            }
            "F" | "D" => {
                data.fill(91);
                if w[0] == "F" {
                    lane!(hand, fill_rect(&mut data, number(w[1]), number(w[2]), number(w[3]),
                        number(w[4]), number(w[5]), number(w[6]), number(w[7])));
                } else {
                    lane!(hand, draw_text(&mut data, number(w[1]), number(w[2]), &text(w[3])));
                }
                pixels.seek(SeekFrom::Start(number(w[w.len() - 1]))).unwrap();
                pixels.read_exact(&mut expected).unwrap();
                if data == expected {
                    None
                } else {
                    data.iter().zip(&expected).position(|(got, want)| got != want)
                        .map(|i| format!("byte {i}: expected {}, got {}", expected[i], data[i]))
                }
            }
            _ => panic!("unknown case kind {}", w[0]),
        };
        if let Some(diff) = diff {
            failures += 1;
            if failures <= 4 { println!("case {} ({}): {diff}", index + 1, w[0]); }
        }
    }
    println!("{count} cases, {failures} mismatches");
    failures == 0
}

fn perf(rounds: usize) {
    let mut data = vec![91; RGBA];
    let keys = vec!["kind".into(), "windowId".into()];
    let rect_keys: Vec<String> = Vec::new();
    let labels = ["0:12.4", "1:03.0", "12:35.8", "24:17.2"];
    for (cell, reps) in [("fill_rect L", 8), ("draw_text M", 200), ("parse_target S", 20000)] {
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..rounds {
            for slot in 0..2 {
                let index = (round + slot) % 2;
                let hand = index == 0;
                let start = Instant::now();
                for _ in 0..reps {
                    match cell {
                        "fill_rect L" => {
                            lane!(hand, fill_rect(black_box(&mut data), 0, 0, 1560, 920, 13, 17, 23));
                            black_box(&data);
                        }
                        "draw_text M" => {
                            for (i, label) in labels.iter().enumerate() {
                                lane!(hand, draw_text(black_box(&mut data), 340 + (i % 2) as i64 * 776,
                                    443 + (i / 2) as i64 * 460, black_box(label)));
                            }
                            black_box(&data);
                        }
                        _ => {
                            black_box(lane!(hand, parse_target(true, 1, black_box(&keys), 1, black_box("window:42"),
                                0, "", 0, "", 0, &rect_keys, false)));
                        }
                    }
                }
                times[index].push(start.elapsed().as_nanos() as f64 / f64::from(reps));
            }
        }
        for lane in &mut times { lane.sort_by(f64::total_cmp); }
        let h = times[0][rounds / 2];
        let p = times[1][rounds / 2];
        println!("smoke only, owed to REMEAS-3: {cell}, hand {h:.1} ns, Pruv {p:.1} ns, {:.3}x", p / h);
    }
}

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "hand" | "pruv" => if !cases(args[1] == "hand", &args[2], &args[3]) {
            return std::process::ExitCode::from(1);
        },
        "perf" => perf(number(&args[2])),
        _ => panic!("expected hand, pruv, or perf"),
    }
    std::process::ExitCode::SUCCESS
}
