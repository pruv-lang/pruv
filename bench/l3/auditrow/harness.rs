#![allow(dead_code)]

#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;
#[path = "hand/auditrow.rs"]
mod hand;

use std::hint::black_box;
use std::time::{Duration, Instant};

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! evaluate {
    ($imp:ident, $entry:expr, $words:expr) => {{
        let mut words = $words;
        macro_rules! text {
            () => { &decode(words.next().unwrap()) };
        }
        macro_rules! int {
            () => { words.next().unwrap().parse::<i64>().unwrap() };
        }
        macro_rules! flag {
            () => { int!() != 0 };
        }
        let result = match $entry {
            "text_max" => $imp::text_max(),
            "list_max" => $imp::list_max(),
            "page_max" => $imp::page_max(),
            "id_ok" => i64::from($imp::id_ok(text!())),
            "key_ok" => i64::from($imp::key_ok(text!())),
            "text_cut" => $imp::text_cut(text!()),
            "value_code" => $imp::value_code(int!(), flag!()),
            "actor_code" => $imp::actor_code(int!(), flag!(), flag!(), flag!()),
            "cutoff_of" => $imp::cutoff_of(int!(), int!()),
            "month_expired" => i64::from($imp::month_expired(text!(), int!(), int!())),
            "newer_first" => $imp::newer_first(text!(), text!(), text!(), text!()),
            "keep_event" => i64::from($imp::keep_event(
                flag!(), text!(), text!(), text!(), text!(), text!(), text!(), text!(), text!(), text!(),
            )),
            "page_limit" => $imp::page_limit(flag!(), int!()),
            "page_more" => i64::from($imp::page_more(int!(), int!())),
            op => panic!("unknown entry {op}"),
        };
        assert!(words.next().is_none());
        result
    }};
}

fn measure(mut check: impl FnMut(usize) -> bool) -> (Duration, usize) {
    let start = Instant::now();
    let mut count = 0;
    for i in 0..1_000_000 {
        count += usize::from(black_box(check(black_box(i))));
    }
    (start.elapsed(), count)
}

macro_rules! cell {
    ($imp:ident, "keep_event") => {
        measure(|i| $imp::keep_event(
            i % 17 == 0, black_box("2026-11-01"), black_box(["a", "b", "c"][i % 3]), black_box("2026-10-01"),
            black_box("2026-11-01|b"), black_box("session"), black_box("session"), black_box("p"),
            black_box(""), black_box("p"),
        ))
    };
    ($imp:ident, "month_expired") => {
        measure(|i| $imp::month_expired(
            black_box(["app-2026-10.jsonl", "app-2026-11.jsonl", "door-2026-10.jsonl"][i % 3]),
            black_box(1), black_box(1794700800000),
        ))
    };
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    macro_rules! run_cell {
        ($name:tt) => {
            for round in 0..rounds {
                let ((hand, h), (pruv, p)) = if round % 2 == 0 {
                    (cell!(hand, $name), cell!(sol, $name))
                } else {
                    let pruv = cell!(sol, $name);
                    (cell!(hand, $name), pruv)
                };
                assert_eq!(h, p);
                println!(
                    "{} round {}: hand {:.3} ms, pruv {:.3} ms, pruv/hand {:.3}",
                    $name, round + 1, hand.as_secs_f64() * 1000.0,
                    pruv.as_secs_f64() * 1000.0, pruv.as_secs_f64() / hand.as_secs_f64(),
                );
            }
        };
    }
    run_cell!("keep_event");
    run_cell!("month_expired");
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        return perf(args[2].parse().unwrap());
    }
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let mut words = line.split_whitespace();
        let entry = words.next().unwrap();
        let value = match args[1].as_str() {
            "hand" => evaluate!(hand, entry, words),
            #[cfg(not(hand_only))]
            "pruv" => evaluate!(sol, entry, words),
            mode => panic!("unknown mode {mode}"),
        };
        println!("{value}");
    }
}
