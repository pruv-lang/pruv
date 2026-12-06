#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;
#[path = "hand/wtchoice.rs"]
mod hand;

#[cfg(pruv)]
use std::{hint::black_box, time::Instant};

#[derive(Clone, Copy)]
enum Lane {
    Hand,
    #[cfg(pruv)]
    Pruv,
}

macro_rules! dispatch {
    ($lane:expr, $module:ident => $body:expr) => {{
        match $lane {
            Lane::Hand => { use hand as $module; $body }
            #[cfg(pruv)]
            Lane::Pruv => { use sol as $module; $body }
        }
    }};
}

fn decode(word: &str) -> String {
    let hex = word.strip_prefix('x').unwrap();
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn case(input: &str, lane: Lane) -> String {
    let words: Vec<_> = input.split_whitespace().collect();
    let n = |i: usize| words[i].parse::<i64>().unwrap();
    let b = |i| n(i) != 0;
    let s = |i: usize| decode(words[i]);
    let present = |i: usize| words[i] != "-";
    dispatch!(lane, m => match words[0] {
        "root" => u8::from(m::chat_folder_root(b(1), &s(2), &s(3), b(4))).to_string(),
        "place" => m::place_for(b(1), b(2)).to_string(),
        "known" => {
            let row = m::known_folder(b(1), b(2), n(3), b(4), b(5), n(6));
            format!("{},{}", row.state, u8::from(row.lookup))
        }
        "kind" => m::folder_kind(n(1), b(2), b(3), &s(4), &s(5)).to_string(),
        "git" => u8::from(m::git_folder(n(1))).to_string(),
        "plain" => u8::from(m::plain_folder(n(1))).to_string(),
        "name" => {
            let row = m::folder_name(&s(1));
            format!("{},{}", row.start, row.end)
        }
        "branch" => m::current_branch_source(n(1), present(2), present(3)).to_string(),
        "choose" => m::place_choice(n(1), n(2)).to_string(),
        "stale" => u8::from(m::base_stale(b(1), b(2), n(3))).to_string(),
        "fresh" => u8::from(m::base_fresh(b(1), b(2), n(3))).to_string(),
        "base" => m::base_choice_op(&s(1), &s(2)).to_string(),
        "isolate" => {
            let row = m::isolation_for(b(1), n(2), b(3), b(4));
            format!("{},{}", row.kind, u8::from(row.send_base))
        }
        _ => panic!("Unknown case {input}"),
    })
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    let long_name = format!("folder/{}\\", "\u{e9}".repeat(4096));
    for (cell, iterations) in [
        ("folder_name L", 10_000), ("folder_kind tiny", 500_000),
        ("place_choice tiny", 500_000), ("known_folder M", 500_000),
    ] {
        let sample = |lane| {
            let start = Instant::now();
            let mut sum = 0;
            for i in 0..iterations {
                let i = black_box(i);
                sum += dispatch!(lane, m => match cell {
                    "folder_name L" => {
                        let row = black_box(m::folder_name(black_box(long_name.as_str())));
                        (row.end - row.start) as i64
                    }
                    "folder_kind tiny" => m::folder_kind(i % 3, i % 5 == 0, i % 7 == 0,
                        black_box(if i % 2 == 0 { "main" } else { "" }), black_box("")),
                    "place_choice tiny" => m::place_choice(i % 3, i % 4),
                    "known_folder M" => {
                        let row = m::known_folder(i % 7 == 0, i % 11 == 0, i % 3, i % 5 == 0,
                            i % 2 == 0, 9999 + i % 3);
                        row.state * 2 + i64::from(row.lookup)
                    }
                    _ => unreachable!(),
                });
            }
            (start.elapsed().as_nanos(), black_box(sum))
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
        let h = hand[rounds / 2];
        let p = pruv[rounds / 2];
        println!("{cell}: hand {h} ns, Pruv {p} ns / {iterations} calls, {:.3}x", p as f64 / h as f64);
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
