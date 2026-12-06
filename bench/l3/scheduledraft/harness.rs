#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

#[cfg(pruv)]
use std::{hint::black_box, time::Instant};

fn decode(word: &str) -> String {
    let hex = &word[1..];
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

#[derive(Clone, Copy)]
enum Lane {
    Hand,
    #[cfg(pruv)]
    Pruv,
}

macro_rules! call {
    ($lane:expr, $entry:ident($($arg:expr),*)) => {
        match $lane {
            Lane::Hand => hand::$entry($($arg),*),
            #[cfg(pruv)]
            Lane::Pruv => sol::$entry($($arg),*),
        }
    };
}


macro_rules! triple {
    ($lane:expr, $entry:ident($($arg:expr),*); $a:ident, $b:ident) => {{
        match $lane {
            Lane::Hand => {
                let v = hand::$entry($($arg),*);
                [v.code, v.$a, v.$b]
            }
            #[cfg(pruv)]
            Lane::Pruv => {
                let v = sol::$entry($($arg),*);
                [v.code, v.$a, v.$b]
            }
        }
    }};
}

macro_rules! with_spans {
    ($lane:expr, $entry:ident($text:expr), $consume:expr) => {
        match $lane {
            Lane::Hand => $consume(hand::$entry($text).as_slice()),
            #[cfg(pruv)]
            Lane::Pruv => $consume(sol::$entry($text).as_slice()),
        }
    };
}

fn show(values: &[i64]) -> String {
    let fields: Vec<_> = values.iter().map(i64::to_string).collect();
    format!("[{}]", fields.join(","))
}

fn case(line: &str, lane: Lane) -> String {
    let w: Vec<_> = line.split_whitespace().collect();
    let n = |i: usize| w[i].parse::<i64>().unwrap();
    let b = |i: usize| n(i) != 0;
    let s = |i: usize| decode(w[i]);
    match w[0] {
        "S" => with_spans!(lane, split_list(&s(1)), show),
        "U" => with_spans!(lane, author_list(&s(1)), show),
        "T" => call!(lane, timed_check(n(1), &s(2), &s(3), n(4))).to_string(),
        "C" => call!(lane, chat_choice(&s(1), &s(2))).to_string(),
        "K" | "A" => show(&match w[0] {
            "K" => triple!(lane, task_check(
                &s(1), &s(2), b(3), n(4), &s(5), &s(6), n(7), &s(8), b(9), &s(10),
                n(11), b(12), &s(13)
            ); every_seconds, timeout_seconds),
            "A" => triple!(lane, ai_check(
                &s(1), &s(2), &s(3), n(4), b(5), n(6), &s(7), &s(8), &s(9), n(10),
                b(11), b(12), b(13), n(14), &s(15), b(16), b(17), &s(18), b(19), &s(20),
                &s(21), &s(22), b(23), &s(24), &s(25), &s(26)
            ); max_runs, flags),
            _ => unreachable!(),
        }),
        _ => panic!("Unknown case {line}"),
    }
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    let command = "echo 한🦀 ".repeat(180);
    let when = "한🦀 ".repeat(150);
    let labels = (0..2048).map(|i| format!(" item-{}🦀 ", i % 1024)).collect::<Vec<_>>().join(",");
    for cell in ["ai_check M", "task_check M", "split_list L"] {
        let iterations = if cell == "split_list L" { 100 } else { 1000 };
        let sample = |lane| {
            let start = Instant::now();
            let mut sum = 0;
            for _ in 0..iterations {
                let value: i64 = match cell {
                    "ai_check M" => triple!(lane, ai_check("n", "p", "/git", 2, true,
                        0, "", "", "T", 0, false, false, false, 0, "echo ok", true,
                        true, "main", true, "999", "date", "time", true, "date", "time",
                        black_box(when.as_str())); max_runs, flags).into_iter().sum(),
                    "task_check M" => triple!(lane, task_check("n", "/git", false, 5, "", "",
                        0, "86400", true, "", 0, false, black_box(command.as_str()));
                        every_seconds, timeout_seconds).into_iter().sum(),
                    _ => with_spans!(lane, split_list(black_box(labels.as_str())),
                                     |spans: &[i64]| spans.iter().sum::<i64>()),
                };
                sum += black_box(value);
            }
            (start.elapsed().as_nanos(), sum)
        };
        let (mut hand, mut pruv) = (Vec::new(), Vec::new());
        for round in 0..rounds {
            let (h, p) = if round % 2 == 0 {
                (sample(Lane::Hand), sample(Lane::Pruv))
            } else {
                let p = sample(Lane::Pruv);
                (sample(Lane::Hand), p)
            };
            assert_eq!(h.1, p.1);
            hand.push(h.0);
            pruv.push(p.0);
        }
        hand.sort_unstable();
        pruv.sort_unstable();
        println!("{cell}: hand {} ns, Pruv {} ns per {iterations} calls",
                 hand[rounds / 2], pruv[rounds / 2]);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(pruv)]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    assert_eq!(args[1], "cases");
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let hand = case(line, Lane::Hand);
        #[cfg(pruv)]
        println!("{hand}|{}", case(line, Lane::Pruv));
        #[cfg(not(pruv))]
        println!("{hand}");
    }
}
