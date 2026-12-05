#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::{fmt::Write, hint::black_box, time::Instant};

trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for b in bytes { write!(result, "{b:02x}").unwrap(); }
    result
}

fn ints(values: &[i64]) -> String {
    format!("{values:?}").replace(' ', "")
}

macro_rules! call {
    ($module:ident, $op:expr, $src:expr, $args:expr) => {{
        let args = $args;
        match $op {
            "prefix" => $module::link_prefix($src).to_string(),
            "start" => $module::link_start($src).to_string(),
            "read" => ints($module::link_read($src, args[0]).as_slice()),
            "href" => hex($module::link_href($src, args[0], args[1], args[2]).bytes()),
            "tail" => ints($module::open_tail($src).as_slice()),
            "without" => hex($module::without_open_tail($src).bytes()),
            _ => panic!("unknown case"),
        }
    }};
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    for (size, count, width, line) in [
        ("M", 100, 512, 16 * 1024),
        ("L", 10_000, 1020, 1024 * 1024),
    ] {
        let targets: Vec<_> = (0..count).map(|i| format!("[{i}](/a {})", "x".repeat(width))).collect();
        let brackets = format!("{}[x](/a b)", "[".repeat(line - 9));
        let tail = format!("{}\n{} ![label](<target", "prior", "x".repeat(line));
        for round in 0..rounds {
            // Alternate the first lane to reduce order bias.
            for lane in [round % 2, 1 - round % 2] {
                macro_rules! measure {
                    ($module:ident, $label:literal, $body:expr) => {{
                        let now = Instant::now();
                        $body;
                        println!("{size} round {} {lane} {} {:?} smoke", round + 1, $label, now.elapsed());
                    }};
                }
                macro_rules! cells {
                    ($module:ident) => {{
                        measure!($module, "link_read", for src in &targets {
                            let _ = black_box($module::link_read(black_box(src), 0));
                        });
                        measure!($module, "link_start", {
                            let _ = black_box($module::link_start(black_box(&brackets)));
                        });
                        measure!($module, "without_open_tail", {
                            let _ = black_box($module::without_open_tail(black_box(&tail)));
                        });
                    }};
                }
                if lane == 0 { cells!(hand); } else { cells!(pruv); }
            }
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let mut fields = line.split('\t');
        let op = fields.next().unwrap();
        let encoded = fields.next().unwrap();
        let bytes = (0..encoded.len()).step_by(2)
            .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16).unwrap()).collect();
        let text = String::from_utf8(bytes).unwrap();
        let numbers: Vec<i64> = fields.map(|field| field.parse().unwrap()).collect();
        let result = match args[1].as_str() {
            "hand" => call!(hand, op, &text, &numbers),
            #[cfg(not(hand_only))]
            "pruv" => call!(pruv, op, &text, &numbers),
            _ => panic!("unknown lane"),
        };
        println!("{result}");
    }
}
