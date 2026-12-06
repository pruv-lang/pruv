#[path = "hand/smallin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

#[cfg(not(hand_only))]
use std::{hint::black_box, time::Instant};

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.int() == 1
    }
}

macro_rules! decide {
    ($lane:ident, $wire:ident) => {{
        let group = $wire.int();
        let kind = $wire.int();
        let object = $wire.flag();
        match group {
            0 => $lane::session_parent_verdict(kind, object, &$wire.string(), &$wire.string()),
            1 => $lane::command_allows_verdict(kind, object, &$wire.string(), &$wire.string(),
                                               $wire.flag(), $wire.flag(), $wire.int()),
            2 => $lane::attachment_clips_verdict(kind, object, &$wire.string(), &$wire.string(),
                                                 $wire.flag()),
            3 => $lane::cli_verdict(object, $wire.flag(), $wire.flag(), $wire.flag(), $wire.int()),
            4 => {
                let array = $wire.flag();
                let confirmed = $wire.flag();
                let count = $wire.int() as usize;
                let mut keys = Vec::with_capacity(count);
                let mut facts = Vec::with_capacity(count);
                for _ in 0..count {
                    facts.push($wire.int());
                    keys.push($wire.string());
                }
                $lane::settings_compare_verdict(kind, object, array, &keys, &facts, confirmed)
            }
            5 => $lane::budget_verdict(object, &$wire.string(), &$wire.string(), $wire.int(), $wire.int()),
            6 => $lane::session_approval_verdict(object, &$wire.string(), $wire.int()),
            _ => panic!("unknown group {group}"),
        }
    }};
}

#[cfg(not(hand_only))]
fn ns_per_call(iterations: u32, mut call: impl FnMut() -> i64) -> f64 {
    let start = Instant::now();
    for _ in 0..iterations {
        black_box(call());
    }
    start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations)
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let keys: Vec<_> = (0..32).map(|i| format!("{i:02}{}", "한😀".repeat(20))).collect();
    let facts = vec![0; keys.len()];
    println!("smoke, PC Linux; ns/call; pruv/hand");
    for (name, iterations) in [("settings-M", 20_000), ("cli-tiny", 2_000_000)] {
        let mut max_ratio = 0.0_f64;
        for round in 0..rounds {
            macro_rules! time {
                ($lane:ident) => {
                    ns_per_call(iterations, || match name {
                        "settings-M" => $lane::settings_compare_verdict(
                            black_box(2), black_box(true), black_box(true), black_box(&keys),
                            black_box(&facts), black_box(true),
                        ),
                        _ => $lane::cli_verdict(black_box(true), black_box(true),
                                               black_box(true), black_box(true), black_box(200)),
                    })
                };
            }
            let (hand, pruv) = if round % 2 == 0 {
                (time!(hand), time!(pruv))
            } else {
                let pruv = time!(pruv);
                (time!(hand), pruv)
            };
            let ratio = pruv / hand;
            max_ratio = max_ratio.max(ratio);
            println!("{name} round {}: {hand:.2} {pruv:.2} {ratio:.3}x", round + 1);
        }
        println!("{name} max: {max_ratio:.3}x");
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let input = args.next().unwrap();
    #[cfg(not(hand_only))]
    if lane == "perf" {
        perf(input.parse().unwrap());
        return;
    }
    let input = std::fs::read_to_string(input).unwrap();
    for line in input.lines() {
        let mut wire = Wire(line.split_whitespace());
        let verdict = match lane.as_str() {
            "hand" => decide!(hand, wire),
            #[cfg(not(hand_only))]
            "pruv" => decide!(pruv, wire),
            _ => panic!("unknown lane {lane}"),
        };
        assert!(wire.0.next().is_none());
        println!("{verdict}");
    }
}
