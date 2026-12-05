#![allow(dead_code, unused_imports)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl Input<'_> {
    fn word(&mut self) -> &str { self.0.next().unwrap() }
    fn num(&mut self) -> i64 { self.word().parse().unwrap() }
    fn text(&mut self) -> String {
        let token = self.word();
        if token == "-" { return String::new(); }
        let bytes = (0..token.len()).step_by(2)
            .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap())
            .collect();
        String::from_utf8(bytes).unwrap()
    }
    fn list<T>(&mut self, read: fn(&mut Self) -> T) -> Vec<T> {
        (0..self.num()).map(|_| read(self)).collect()
    }
}

fn text_result(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "S-".into(); }
    let mut out = String::with_capacity(1 + bytes.len() * 2);
    out.push('S');
    for &byte in bytes {
        const HEX: &[u8] = b"0123456789abcdef";
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 15)]));
    }
    out
}

macro_rules! lane {
    ($module:ident, $case:ident, $bench:ident, $bytes:ident) => {
        fn $case(line: &str) -> String {
            let mut input = Input(line.split_whitespace());
            match input.word() {
                "git" => {
                    let err = input.text();
                    let out = input.text();
                    let timed_out = input.num() != 0;
                    let timeout = input.text();
                    let empty = input.text();
                    text_result($module::git_reason_en(&err, &out, timed_out, &timeout, &empty).$bytes())
                }
                "body" => text_result($module::held_body(&input.text()).$bytes()),
                op @ ("reason" | "held") => {
                    let held = op == "held";
                    let present = input.num() != 0;
                    let valid = input.num() != 0;
                    let known = input.num() != 0;
                    let key = input.text();
                    let ko = input.text();
                    let en = input.text();
                    let names = input.list(Input::text);
                    let values = input.list(Input::text);
                    let fallback = input.text();
                    if held {
                        let result = $module::held_notice(
                            present, valid, known, &key, &ko, &en, &names, &values, &fallback);
                        format!("{} {} {}", u8::from(result.present),
                                text_result(result.reason.as_bytes()), text_result(result.reason_en.as_bytes()))
                    } else {
                        let result = $module::wire_reason(
                            present, valid, known, &key, &ko, &en, &names, &values, &fallback);
                        format!("{} {}", text_result(result.reason.as_bytes()),
                                text_result(result.reason_en.as_bytes()))
                    }
                }
                op => panic!("unknown operation {op}"),
            }
        }

        fn $bench(cell: &str) -> f64 {
            let iterations = 20_000;
            let start;
            match cell {
                "git_reason_en-M" | "git_reason_en-L" => {
                    let output = if cell == "git_reason_en-L" {
                        "git: failed\n".repeat(5461)
                    } else {
                        format!("{}\n{}\n{}", "é".repeat(90), "한".repeat(90), "😀".repeat(60))
                    };
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::git_reason_en(
                            black_box(&output), black_box(""), black_box(false),
                            black_box("timeout"), black_box("empty")));
                    }
                }
                "wire_reason-M" => {
                    let names = vec![String::from("list")];
                    let values = vec!["feature/한글 ".repeat(12)];
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::wire_reason(
                            black_box(true), black_box(true), black_box(true),
                            black_box("wireRemote.blocked.restart"), black_box("재시작 대기: {listKo}"),
                            black_box("Restart blocked: {listEn}"), black_box(&names),
                            black_box(&values), black_box("fallback")));
                    }
                }
                "held_body-tiny" => {
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::held_body(black_box("사용자 요청")));
                    }
                }
                _ => panic!("unknown cell {cell}"),
            }
            start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations)
        }
    };
}

lane!(hand, hand_case, hand_bench, as_bytes);
#[cfg(all(not(hand_only), not(llvm)))]
lane!(sol, pruv_case, pruv_bench, as_bytes);
#[cfg(all(not(hand_only), llvm))]
lane!(sol, pruv_case, pruv_bench, as_slice);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        let bench = match args[2].as_str() {
            "hand" => hand_bench,
            #[cfg(not(hand_only))]
            "pruv" => pruv_bench,
            _ => panic!("unknown lane"),
        };
        println!("{}", bench(&args[3]));
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        #[cfg(hand_only)]
        println!("{}", hand_case(&line));
        #[cfg(not(hand_only))]
        println!("{}|{}", hand_case(&line), pruv_case(&line));
    }
}
