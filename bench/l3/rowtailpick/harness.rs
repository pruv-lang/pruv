#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    let bytes = (0..word.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    if bytes.is_empty() {
        return "-".to_owned();
    }
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").unwrap();
    }
    out
}

macro_rules! encode_text {
    (hand, $value:expr) => { encode($value.as_bytes()) };
    (pruv, $value:expr) => {{
        let value = $value;
        #[cfg(llvm_backend)]
        let bytes = value.as_slice();
        #[cfg(not(llvm_backend))]
        let bytes = value.as_bytes();
        encode(bytes)
    }};
}

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let args = $args;
        let num = |i: usize| args[i].parse::<i64>().unwrap();
        let flag = |i: usize| num(i) != 0;
        match $op {
            "keyed" => $lane::keyed_end(&decode(args[0])).to_string(),
            "tool" => $lane::tool_key_code(num(0), num(1)).to_string(),
            "earliest" => {
                let split = 1 + num(0) as usize;
                let statuses = (1..split).map(num).collect::<Vec<_>>();
                let created = args[split..].iter().map(|word| decode(word)).collect::<Vec<_>>();
                $lane::earliest_pending(&statuses, &created).to_string()
            }
            "agents" | "last" | "deepest" => {
                let split = 1 + num(0) as usize;
                let left = (1..split).map(num).collect::<Vec<_>>();
                let right = (split..args.len()).map(num).collect::<Vec<_>>();
                match $op {
                    "agents" => {
                        let pair = $lane::agent_pick(&left, &right);
                        let pair = pair.as_slice();
                        assert_eq!(pair.len(), 2);
                        format!("{},{}", pair[0], pair[1])
                    }
                    "last" => $lane::last_running(&left, &right).to_string(),
                    _ => $lane::deepest_project(&left, &right).to_string(),
                }
            }
            "running" => $lane::running_code(flag(0), flag(1), num(2), flag(3),
                num(4), flag(5), flag(6)).to_string(),
            "streaming" => i64::from($lane::streaming(num(0))).to_string(),
            "drop" => encode_text!($lane, $lane::drop_fence_lines(&decode(args[0]))),
            "preview" => $lane::preview_code(flag(0), num(1), flag(2), flag(3), flag(4)).to_string(),
            "attention" => {
                let kinds = (1..args.len()).map(num).collect::<Vec<_>>();
                i64::from($lane::attention_has(&kinds, num(0))).to_string()
            }
            "origin" => $lane::worktree_origin_code(flag(0), flag(1), flag(2), num(3)).to_string(),
            op => panic!("Unknown operation: {op}"),
        }
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_ascii_whitespace();
        let op = words.next().unwrap();
        let args = words.collect::<Vec<_>>();
        let args = args.as_slice();
        println!("{}|{}", dispatch!(hand, op, args), dispatch!(pruv, op, args));
    }
}

fn time(lane: &str, cell: &str, call: impl FnOnce()) {
    let start = Instant::now();
    call();
    println!("perf {lane} {cell} {}", start.elapsed().as_nanos());
}

fn perf(rounds: usize, n: usize) {
    let chunk = "~~~rust\nlet x = 1;\n\n한글🙂\n~~~\n";
    let mut reply = chunk.repeat(1_048_576 / chunk.len());
    reply.push_str(&"x".repeat(1_048_576 - reply.len()));
    let statuses = (0..n).map(|i| i as i64 % 3).collect::<Vec<_>>();
    let created = (0..n).map(|i| format!("2026-12-05T00:00:{:07}", n - i)).collect::<Vec<_>>();
    let kinds = (0..n).map(|i| if i == 0 { 0 } else { 5 }).collect::<Vec<_>>();
    let contains = vec![1; n];
    let lengths = (0..n as i64).collect::<Vec<_>>();

    macro_rules! lane {
        ($module:ident) => {{
            let name = stringify!($module);
            time(name, "drop_fence_lines", || {
                black_box($module::drop_fence_lines(black_box(&reply)));
            });
            time(name, "earliest_pending", || {
                black_box($module::earliest_pending(black_box(&statuses), black_box(&created)));
            });
            time(name, "preview_code", || {
                for i in 0..1_000_000 {
                    black_box($module::preview_code(black_box(true), black_box(i % 7),
                        black_box(i % 2 == 0), black_box(i % 3 == 0), black_box(i % 5 == 0)));
                }
            });
            time(name, "last_running", || {
                black_box($module::last_running(black_box(&kinds), black_box(&statuses)));
            });
            time(name, "deepest_project", || {
                black_box($module::deepest_project(black_box(&contains), black_box(&lengths)));
            });
        }};
    }
    for round in 0..rounds {
        if round % 2 == 0 {
            lane!(hand);
            lane!(pruv);
        } else {
            lane!(pruv);
            lane!(hand);
        }
    }
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        other => panic!("Unknown mode: {other}"),
    }
}
