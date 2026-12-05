#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

#[cfg(not(hand_only))]
use std::hint::black_box;
use std::io::{self, BufRead};
#[cfg(not(hand_only))]
use std::time::Instant;

fn decode(word: &str) -> String {
    if word == "_" {
        return String::new();
    }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! vector_result {
    (hand, $value:expr) => { $value };
    (pruv, $value:expr) => {{
        let value = $value;
        #[cfg(llvm_backend)]
        let value = value.as_slice().to_vec();
        value
    }};
}

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let args = $args;
        let n = |i: usize| args[i].parse::<i64>().unwrap();
        let b = |i: usize| n(i) != 0;
        let s = |i: usize| decode(args[i]);
        match $op {
            "K" => [
                $lane::command_max,
                $lane::session_max,
                $lane::value_max,
                $lane::default_idle,
                $lane::default_retry_max,
                $lane::default_retry_delay,
                $lane::default_ai_daily,
                $lane::idle_min,
                $lane::idle_max,
                $lane::retry_max_min,
                $lane::retry_max_max,
                $lane::retry_delay_min,
                $lane::retry_delay_max,
                $lane::ai_daily_min,
                $lane::ai_daily_max,
                $lane::max_depth_min,
                $lane::max_depth_max,
                $lane::max_per_root_min,
                $lane::max_per_root_max,
                $lane::max_per_hour_min,
                $lane::max_per_hour_max,
            ][n(0) as usize]().to_string(),
            "W" => ($lane::within(b(0), n(1), n(2), n(3)) as u8).to_string(),
            "C" => $lane::command_code(&s(0)).to_string(),
            "D" => $lane::deliver_code(b(0), &s(1), b(2), b(3), &s(4)).to_string(),
            "N" => $lane::numbers_code(b(0), n(1), b(2), n(3), b(4), n(5), b(6), n(7)).to_string(),
            "H" => $lane::chain_code(b(0), b(1), n(2), b(3), n(4), b(5), n(6)).to_string(),
            "A" => $lane::check_all(
                &s(0), b(1), n(2), b(3), n(4), b(5), n(6), b(7), n(8),
                b(9), &s(10), b(11), b(12), &s(13), b(14), b(15), n(16),
                b(17), n(18), b(19), n(20),
            ).to_string(),
            "T" => {
                let range = vector_result!($lane, $lane::trim_range(&s(0)));
                assert_eq!(range.len(), 2);
                format!("{},{}", range[0], range[1])
            }
            "P" => ($lane::keep_prefix(b(0), &s(1)) as u8).to_string(),
            "M" => $lane::merge_pick(n(0), b(1)).to_string(),
            _ => panic!("unknown fixture {}", $op),
        }
    }};
}

#[cfg(not(hand_only))]
macro_rules! measure {
    ($lane:ident, $cell:expr, $commands:expr) => {{
        let start = Instant::now();
        match $cell {
            "command_L" => {
                for i in 0..100_000 {
                    black_box($lane::command_code(black_box($commands[i % 4].as_str())));
                }
            }
            "check_all_M" => {
                for _ in 0..100_000 {
                    let (command, session, prefix) = black_box((" echo\tready ", " lair-42 ", "result: "));
                    let (idle, retry, delay, ai, depth, root, hour) = black_box((120, 3, 5, 10, 4, 10, 30));
                    let present = black_box(true);
                    black_box($lane::check_all(
                        command, present, idle, present, retry, present, delay, present, ai,
                        present, session, present, present, prefix, present, present, depth,
                        present, root, present, hour,
                    ));
                }
            }
            "merge_pick" => {
                for i in 0..1_000_000 {
                    black_box($lane::merge_pick(black_box(i % 3), black_box(i % 2 != 0)));
                }
            }
            _ => unreachable!(),
        }
        println!("{} {} {}", stringify!($lane), $cell, start.elapsed().as_nanos());
    }};
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let commands = ["x".repeat(1999), "é".repeat(2000), "한".repeat(2001), "😀".repeat(1000)];
    for cell in ["command_L", "check_all_M", "merge_pick"] {
        for round in 0..rounds {
            if round % 2 == 0 {
                measure!(hand, cell, commands);
                measure!(pruv, cell, commands);
            } else {
                measure!(pruv, cell, commands);
                measure!(hand, cell, commands);
            }
        }
    }
}

fn main() {
    #[cfg(not(hand_only))]
    {
        let args: Vec<_> = std::env::args().collect();
        if args[1] == "perf" {
            perf(args[2].parse().unwrap());
            return;
        }
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        let input = &words[1..];
        let hand = dispatch!(hand, words[0], input);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{hand}|{}", dispatch!(pruv, words[0], input));
    }
}
