#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitWhitespace;
use std::time::Instant;

@BOOL_INPUT@

fn num(tokens: &mut SplitWhitespace<'_>) -> i64 {
    tokens.next().unwrap().parse().unwrap()
}

fn flag(tokens: &mut SplitWhitespace<'_>) -> bool {
    num(tokens) != 0
}

fn id(tokens: &mut SplitWhitespace<'_>) -> String {
    let encoded = tokens.next().unwrap();
    if encoded == "-" {
        return String::new();
    }
    let bytes = (0..encoded.len()).step_by(2)
        .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn show_indices(indices: &[i64]) -> String {
    if indices.is_empty() {
        return "-".into();
    }
    indices.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut tokens = line.split_whitespace();
        match tokens.next().unwrap() {
            "kind" => {
                let code = num(&mut tokens);
                println!("{}|{}", hand::is_tool_kind(code) as u8, sol::is_tool_kind(code) as u8);
            }
            "shown" => {
                let (has, in_tools) = (flag(&mut tokens), flag(&mut tokens));
                let (last, index) = (num(&mut tokens), num(&mut tokens));
                println!("{}|{}", hand::shown(has, in_tools, last, index) as u8,
                    sol::shown(has, in_tools, last, index) as u8);
            }
            entry @ ("candidates" | "unlisted") => {
                let (mut activities, mut tools) = (Vec::new(), Vec::new());
                if entry == "unlisted" {
                    for _ in 0..num(&mut tokens) {
                        activities.push(id(&mut tokens));
                        tools.push(flag(&mut tokens));
                    }
                }
                let (mut items, mut auto, mut accepted) = (Vec::new(), Vec::new(), Vec::new());
                for _ in 0..num(&mut tokens) {
                    if entry == "unlisted" {
                        items.push(id(&mut tokens));
                    }
                    auto.push(flag(&mut tokens));
                    accepted.push(flag(&mut tokens));
                }
                let (sol_auto, sol_accepted) = (bool_input(&auto), bool_input(&accepted));
                if entry == "candidates" {
                    println!("{}|{}", show_indices(&hand::candidates(&auto, &accepted)),
                        show_indices(sol::candidates(&sol_auto, &sol_accepted).as_slice()));
                } else {
                    println!("{}|{}", show_indices(&hand::unlisted(&activities, &tools, &items, &auto, &accepted)),
                        show_indices(sol::unlisted(&activities, &bool_input(&tools), &items, &sol_auto, &sol_accepted).as_slice()));
                }
            }
            entry => panic!("unknown fixture entry {entry}"),
        }
        assert!(tokens.next().is_none());
    }
}

fn timed(cell: &str, pruv: bool, run: impl FnOnce()) {
    let start = Instant::now();
    run();
    println!("perf {} {cell} {}", if pruv { "pruv" } else { "hand" }, start.elapsed().as_nanos());
}

fn perf(rounds: usize) {
    for (cell, n, repetitions, has_candidates) in [
        ("unlisted-L", 10_000, 10, true),
        ("unlisted-M", 1_000, 1_000, false),
    ] {
        let activities: Vec<String> = (0..n).map(|i| format!("item-{i}")).collect();
        let items: Vec<String> = (0..n).map(|i| format!("item-{}", i + n / 2)).collect();
        let tools = vec![true; n];
        let auto = vec![has_candidates; n];
        let accepted = vec![true; n];
        let (sol_tools, sol_auto, sol_accepted) = (bool_input(&tools), bool_input(&auto), bool_input(&accepted));
        for round in 0..rounds {
            for pruv in [round % 2 != 0, round % 2 == 0] {
                timed(cell, pruv, || {
                    for _ in 0..repetitions {
                        if pruv {
                            black_box(sol::unlisted(black_box(&activities), black_box(&sol_tools),
                                black_box(&items), black_box(&sol_auto), black_box(&sol_accepted)));
                        } else {
                            black_box(hand::unlisted(black_box(&activities), black_box(&tools),
                                black_box(&items), black_box(&auto), black_box(&accepted)));
                        }
                    }
                });
            }
        }
    }
    for round in 0..rounds {
        for pruv in [round % 2 != 0, round % 2 == 0] {
            // Separate instantiations: a shared fn pointer would block inlining and flatten the ratio.
            if pruv {
                timed("shown-M", true, || shown_calls(sol::shown));
            } else {
                timed("shown-M", false, || shown_calls(hand::shown));
            }
        }
    }
}

fn shown_calls(shown: impl Fn(bool, bool, i64, i64) -> bool) {
    for i in 0..1_000_000 {
        black_box(shown(black_box(true), black_box(i % 3 != 0), black_box(0), black_box(i % 2)));
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("cases") => cases(),
        Some("perf") => perf(args.next().unwrap().parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
