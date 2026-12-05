#![allow(dead_code, unused_imports)]
#[path = "@HAND@"]
mod hand;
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

fn hand_kinds(kinds: Vec<i64>) -> Vec<i64> { kinds }

#[cfg(llvm)]
fn llvm_kinds(kinds: Vec<i64>) -> sol::pruv_owned::PruvOwned<i64> {
    sol::pruv_owned::PruvOwned::from_slice(&kinds)
}

macro_rules! lane {
    ($module:ident, $case:ident, $bench:ident, $bytes:ident, $kinds:ident) => {
        fn $case(line: &str) -> String {
            let mut input = Input(line.split_whitespace());
            let op = input.word().to_owned();
            match op.as_str() {
                "valid" => {
                    let (object, key_is_string, key, args_kind) =
                        (input.num() != 0, input.num() != 0, input.text(), input.num());
                    let kinds = $kinds(input.list(Input::num));
                    u8::from($module::valid_wire(object, key_is_string, &key, args_kind, &kinds)).to_string()
                }
                "legacy" => $module::legacy_pick(&input.text(), &input.list(Input::text))
                    .as_slice().iter().map(i64::to_string).collect::<Vec<_>>().join(" "),
                "render" | "ko" | "local" => {
                    let (valid, known, key, template) =
                        (input.num() != 0, input.num() != 0, input.text(), input.text());
                    let names = input.list(Input::text);
                    let values = input.list(Input::text);
                    match op.as_str() {
                        "render" => $module::render(valid, known, &key, &template, &names, &values)
                            .map(|value| text_result(value.as_bytes())).unwrap_or_else(|| "N".into()),
                        "ko" => text_result($module::wire_ko(
                            valid, known, &key, &template, &names, &values).$bytes()),
                        _ => text_result($module::wire_local(
                            valid, known, &key, &template, &names, &values, &input.text()).$bytes()),
                    }
                }
                _ => panic!("unknown operation {op}"),
            }
        }

        fn $bench(cell: &str) -> f64 {
            let names = ["a", "b", "c", "d"].map(String::from).to_vec();
            let values = ["한", "two", "😀", "four"].map(String::from).to_vec();
            let key = "bench.text";
            let iterations;
            let start;
            match cell {
                "render-L" | "render-M" => {
                    let template = if cell == "render-L" {
                        "{a} {b} {c} {d}\n".repeat(65536)
                    } else {
                        "First {a}, then {b}, {c} and {d}.".into()
                    };
                    iterations = if cell == "render-L" { 8 } else { 20_000 };
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::render(true, true, black_box(key), black_box(&template),
                            black_box(&names), black_box(&values)));
                    }
                }
                "legacy-first-M" | "legacy-last-M" | "legacy-missing-M" => {
                    let (key, old) = match cell {
                        "legacy-first-M" => ("wireRemote.blocked.restart", "list"),
                        "legacy-last-M" => ("wireWork.appAction.planLineStopped", "title"),
                        _ => ("unknown.key", "list"),
                    };
                    let names = [old, "a", "b", "c"].map(String::from).to_vec();
                    iterations = 20_000;
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::legacy_pick(black_box(key), black_box(&names)));
                    }
                }
                "valid-M" => {
                    let kinds = $kinds(vec![0, 1, 0, 1]);
                    iterations = 20_000;
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::valid_wire(true, true, black_box(key), 1, black_box(&kinds)));
                    }
                }
                _ => panic!("unknown cell {cell}"),
            }
            start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations)
        }
    };
}

lane!(hand, hand_case, hand_bench, as_bytes, hand_kinds);
#[cfg(not(llvm))]
lane!(sol, pruv_case, pruv_bench, as_bytes, hand_kinds);
#[cfg(llvm)]
lane!(sol, pruv_case, pruv_bench, as_slice, llvm_kinds);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        let bench = match args[2].as_str() {
            "hand" => hand_bench,
            "pruv" => pruv_bench,
            _ => panic!("unknown lane"),
        };
        println!("{}", bench(&args[3]));
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", hand_case(&line), pruv_case(&line));
    }
}
