#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn number(text: &str) -> i64 {
    text.parse().unwrap()
}

fn id(text: &str) -> String {
    let hex = text.strip_prefix('x').unwrap();
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn rows(word: &str) -> impl Iterator<Item = Vec<&str>> {
    word.split(';').filter(|row| *row != "_").map(|row| row.split(',').collect())
}

fn show(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! constants {
    ($port:ident) => {
        [$port::restart_ask_document_limit(), $port::restart_next_limit(),
         $port::restart_chain_limit(), $port::restart_new_work_tokens(),
         $port::restart_new_work_requests()]
    };
}

fn case(line: &str) {
    let fields: Vec<_> = line.split_ascii_whitespace().collect();
    match fields[0] {
        "constants" => println!("{}|{}", show(&constants!(hand)), show(&constants!(sol))),
        "next" => {
            let kind = number(fields[1]);
            let units = number(fields[2]);
            println!("{}|{}", i64::from(hand::next_ok(kind, units)), i64::from(sol::next_ok(kind, units)));
        }
        "span" => span(number(fields[1]), fields[2], fields[3]),
        _ => panic!("unknown entry"),
    }
}

fn span(slot: i64, turns: &str, records: &str) {
    let (mut ids, mut exec, mut same, mut has, mut tokens, mut user) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for row in rows(turns) {
        ids.push(id(row[0]));
        exec.push(number(row[1]));
        same.push(i64::from(number(row[2]) == slot));
        has.push(i64::from(row[3] != "_"));
        tokens.push(row[3].parse().unwrap_or(0));
        user.push(number(row[4]));
    }

    let (mut after, mut completed, mut restart, mut compact, mut post_tokens) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for row in rows(records) {
        let kind = number(row[2]);
        after.push(id(row[0]));
        completed.push(number(row[1]));
        restart.push(i64::from(kind == 1 && number(row[3]) == 1));
        compact.push(i64::from(kind == 0 && number(row[4]) == slot));
        post_tokens.push(row[5].parse::<i64>().ok());
    }
    let fallback = |record: i64| {
        let index = record as usize;
        let post = post_tokens.get(index).copied().flatten();
        (restart.get(index).copied().unwrap_or(0), i64::from(post.is_some()), post.unwrap_or(0))
    };

    let hand_bounds = hand::boundary(&ids, &after, &completed, &restart, &compact);
    let (r, h, p) = fallback(hand_bounds[1]);
    let hand_len = hand::length_of(hand_bounds[0], &exec, &same, &has, &tokens, &user, r, h, p);
    let sol_bounds = sol::boundary(&ids, &after, &completed, &restart, &compact);
    let sol_bounds = sol_bounds.as_slice();
    let (r, h, p) = fallback(sol_bounds[1]);
    let sol_len = sol::length_of(sol_bounds[0], &exec, &same, &has, &tokens, &user, r, h, p);
    println!("{},{}|{},{}", show(&hand_bounds), show(&hand_len), show(sol_bounds), show(sol_len.as_slice()));
}

fn measure(rounds: usize, cell: &str, hand: impl Fn(), pruv: impl Fn()) {
    let lanes: [(&str, &dyn Fn()); 2] = [("hand", &hand), ("pruv", &pruv)];
    for (_, run) in lanes {
        run();
    }
    for round in 0..rounds {
        for offset in 0..2 {
            let (lane, run) = lanes[(round + offset) % 2];
            let start = Instant::now();
            run();
            println!("time {lane} {cell} {}", start.elapsed().as_nanos());
        }
    }
}

fn perf(rounds: usize) {
    let ids: Vec<_> = (0..10_000).map(|i| i.to_string()).collect();
    let after: Vec<_> = (0..1000).map(|i| ids[i * 7].clone()).collect();
    let completed = vec![1; 1000];
    let restart = vec![0; 1000];
    let compact = vec![1; 1000];
    measure(rounds, "boundary", || {
        black_box(hand::boundary(black_box(&ids), &after, &completed, &restart, &compact));
    }, || {
        black_box(sol::boundary(black_box(&ids), &after, &completed, &restart, &compact));
    });

    let exec = vec![1; 100_000];
    let same = vec![1; 100_000];
    let has: Vec<_> = (0..100_000).map(|i| i64::from(i == 50_000)).collect();
    let tokens: Vec<_> = (0..100_000).collect();
    let user: Vec<_> = (0..100_000).map(|i| i % 2).collect();
    measure(rounds, "length_of", || {
        black_box(hand::length_of(-1, black_box(&exec), &same, &has, &tokens, &user, 0, 0, 0));
    }, || {
        black_box(sol::length_of(-1, black_box(&exec), &same, &has, &tokens, &user, 0, 0, 0));
    });
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                case(&line.unwrap());
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
