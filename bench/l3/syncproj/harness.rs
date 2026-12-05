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
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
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


fn number(value: impl std::fmt::Display) -> String { value.to_string() }

fn vector(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

impl<'a> Input<'a> {
    fn flag(&mut self) -> bool { self.num() != 0 }
}

#[cfg(all(not(hand_only), llvm))]
fn llvm_column<T: Copy>(values: Vec<T>) -> sol::pruv_owned::PruvOwned<T> {
    sol::pruv_owned::PruvOwned::from_slice(&values)
}

macro_rules! lane {
    ($module:ident, $case:ident, $bench:ident, $bytes:ident, $column:path) => {
        fn $case(line: &str) -> String {
            let mut input = Input(line.split_whitespace());
            match input.word() {
                "terminal" => number(u8::from($module::terminal_status(&input.text()))),
                "safe_id" => number(u8::from($module::safe_id(&input.text()))),
                "conflict" => text_result($module::conflict_copy_id(&input.text()).$bytes()),
                "file" => text_result($module::safe_file_name(&input.text()).$bytes()),
                "session" => number($module::session_field(&input.text())),
                "turn" => number($module::turn_field(&input.text(), input.flag(), input.flag())),
                "keep" => number(u8::from($module::compaction_keep(input.flag(), input.flag()))),
                "compaction" => number($module::compaction_field(&input.text())),
                "branch" => number(u8::from($module::branch_field(&input.text()))),
                "ref" => number($module::ref_fields(&input.text(), input.flag(), input.flag())),
                "stamp" => number($module::sync_stamp(
                    input.flag(), input.flag(), input.flag(), input.flag(), input.flag())),
                "valid" => {
                    let object = input.flag();
                    let keys = $column(input.list(Input::flag));
                    let values = $column(input.list(Input::num));
                    number(u8::from($module::vv_valid(object, &keys, &values)))
                }
                op @ ("leq" | "merge" | "equal") => {
                    let ak = input.list(Input::text);
                    let an = $column(input.list(Input::num));
                    let bk = input.list(Input::text);
                    let bn = $column(input.list(Input::num));
                    match op {
                        "leq" => number(u8::from($module::vv_leq(&ak, &an, &bk, &bn))),
                        "equal" => number(u8::from($module::vv_equal(&ak, &an, &bk, &bn))),
                        _ => vector($module::vv_merge(&ak, &an, &bk, &bn).as_slice()),
                    }
                }
                "copy" => {
                    let li = input.list(Input::text);
                    let lp = input.list(Input::text);
                    let lr = input.list(Input::text);
                    let has_winner = input.flag();
                    let wi = input.list(Input::text);
                    let wp = input.list(Input::text);
                    let wr = input.list(Input::text);
                    let tomb = input.list(Input::text);
                    number($module::need_copy(&li, &lp, &lr, has_winner, &wi, &wp, &wr, &tomb))
                }
                op => panic!("unknown operation {op}"),
            }
        }

        fn $bench(cell: &str) -> f64 {
            let iterations: u32 = match cell {
                "need_copy-L" => 5_000,
                "turn_field-tiny" => 5_000_000,
                _ => 100_000,
            };
            let start;
            match cell {
                "vv_leq-M" => {
                    let keys: Vec<_> = (0..64).map(|i| format!("device-{i}")).collect();
                    let versions = $column((0..64).collect::<Vec<i64>>());
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::vv_leq(black_box(&keys), black_box(&versions),
                                                  black_box(&keys), black_box(&versions)));
                    }
                }
                "need_copy-L" => {
                    let ids: Vec<_> = (0..512).map(|i| format!("turn-{i}")).collect();
                    let prompts = vec!["prompt".to_owned(); ids.len()];
                    let replies = vec!["reply".to_owned(); ids.len()];
                    let tomb = Vec::new();
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::need_copy(
                            black_box(&ids), black_box(&prompts), black_box(&replies), black_box(true),
                            black_box(&ids), black_box(&prompts), black_box(&replies), black_box(&tomb)));
                    }
                }
                "safe_file_name-M" => {
                    let name = format!("\u{feff}{}\u{3000}", "해/😀 normal ".repeat(18));
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::safe_file_name(black_box(&name)));
                    }
                }
                "turn_field-tiny" => {
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::turn_field(black_box("execution"), black_box(true), black_box(true)));
                    }
                }
                _ => panic!("unknown cell {cell}"),
            }
            start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations)
        }
    };
}

lane!(hand, hand_case, hand_bench, as_bytes, std::convert::identity);
#[cfg(all(not(hand_only), not(llvm)))]
lane!(sol, pruv_case, pruv_bench, as_bytes, std::convert::identity);
#[cfg(all(not(hand_only), llvm))]
lane!(sol, pruv_case, pruv_bench, as_slice, llvm_column);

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
