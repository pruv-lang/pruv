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
        let number = |i: usize| args[i].parse::<i64>().unwrap();
        match $op {
            "constant" => [
                $lane::reply_min, $lane::reply_max, $lane::selection_min, $lane::selection_max,
                $lane::quote_chars,
            ][number(0) as usize]().to_string(),
            "match" => i64::from($lane::matches_pattern(&decode(args[0]), number(1))).to_string(),
            "model" => {
                let ids = args.iter().map(|word| decode(word)).collect::<Vec<_>>();
                $lane::lightest_model(&ids).to_string()
            }
            "language" => $lane::language_code(&decode(args[0]), number(1)).to_string(),
            "prompt" => encode_text!($lane, $lane::summary_prompt(&decode(args[0]), number(1))),
            "clean" => encode_text!($lane, $lane::clean_reply(&decode(args[0]))),
            "cut" => encode_text!($lane, $lane::cut_units(&decode(args[0]), number(1))),
            "latest" => {
                let split = number(0) as usize + 1;
                let statuses = (1..split).map(number).collect::<Vec<_>>();
                let bodies = (split..args.len()).map(|i| number(i) != 0).collect::<Vec<_>>();
                $lane::latest_finished(&statuses, &bodies).to_string()
            }
            "body" => $lane::reply_body_code(number(0) != 0, number(1)).to_string(),
            "selection" => $lane::selection_code(number(0)).to_string(),
            "reply" => $lane::reply_code(number(0)).to_string(),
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

fn time(call: impl FnOnce()) -> u128 {
    let start = Instant::now();
    call();
    start.elapsed().as_nanos()
}

fn perf(rounds: usize, n: usize) {
    let texts = (0..n).map(|i| {
        let script = ["ABCあ한字", "ABC한字", "ABC漢字漢", "ABCdef"][i % 4];
        (format!("{script} {i} 🙂"), script.chars().count() as i64)
    }).collect::<Vec<_>>();
    let ids = (0..n).map(|i| {
        (0..20).map(|j| {
            let model = if j == i % 20 { "luna" } else { "other" };
            format!("provider-{model}-{i}-{j}")
        }).collect::<Vec<_>>()
    }).collect::<Vec<_>>();
    let replies = (0..n).map(|i| format!(" \t~~~md\n - result {i} 한글 \r\n``` \n"))
        .collect::<Vec<_>>();

    macro_rules! measure {
        ($lane:ident, $round:expr) => {
            let ns = time(|| {
                for (text, letters) in &texts {
                    black_box($lane::language_code(black_box(text), *letters));
                }
            });
            println!("{} {} language {}", $round, stringify!($lane), ns);
            let ns = time(|| {
                for list in &ids {
                    black_box($lane::lightest_model(black_box(list)));
                }
            });
            println!("{} {} model {}", $round, stringify!($lane), ns);
            let ns = time(|| {
                for text in &replies {
                    black_box($lane::clean_reply(black_box(text)));
                }
            });
            println!("{} {} clean {}", $round, stringify!($lane), ns);
        };
    }
    for round in 0..rounds {
        if round % 2 == 0 {
            measure!(hand, round);
            measure!(pruv, round);
        } else {
            measure!(pruv, round);
            measure!(hand, round);
        }
    }
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        mode => panic!("Unknown mode: {mode}"),
    }
}
