#![allow(dead_code)]
// LMAP-QD harness: one input per line, `hand|pruv` on stdout (UTF-8).
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

// A String result is a String on rs/rust and a PruvOwned<u8> on rs/llvm; both are read as text.
trait IntoText { fn into_text(self) -> String; }
impl IntoText for String { fn into_text(self) -> String { self } }
@OUTIMPL@

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn num(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.num() != 0 }
    fn list(&mut self) -> Vec<i64> {
        let token = self.word();
        if token == "-" { return Vec::new(); }
        token.split(',').map(|value| value.parse().unwrap()).collect()
    }
}

// Peak resident set of this process (Linux VmHWM); 0 elsewhere, where the runner falls back to the child's rusage.
fn peak_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).map(|l| l.split_whitespace().nth(1).unwrap().parse().unwrap()))
        .unwrap_or(0)
}

macro_rules! lane {
    ($module:ident, $case:ident, $bench:ident, $ints:ident) => {
        fn $case(line: &str) -> String {
            let mut input = Input(line.split_whitespace());
            let output = match input.word() {
                "resolve_flags" => $module::resolve_flags(
                    input.flag(), input.flag(), input.flag(), input.flag(), input.flag(), input.flag(),
                ).to_string(),
                "blocker_key" => $module::blocker_key(input.num()).to_string(),
                "blocker_count" => $module::blocker_count(input.num(), input.num(), input.num()).to_string(),
                "what_key" => $module::what_key(input.num()).to_string(),
                "blocker_sentence" => $module::blocker_sentence(input.num(), input.num()).into_text(),
                "blocked_sentence" => {
                    let what = input.num();
                    let kinds = $ints(&input.list());
                    let counts = $ints(&input.list());
                    $module::blocked_sentence(what, &kinds, &counts).into_text()
                }
                op => panic!("unknown operation {op}"),
            };
            assert!(input.0.next().is_none(), "extra input");
            output
        }

        fn $bench(cell: &str) -> f64 {
            let iterations: u32;
            let start;
            match cell {
                "blocked_sentence-M" => {
                    let kinds = $ints(&(0..256).map(|i| i % 7).collect::<Vec<i64>>());
                    let counts = $ints(&(0..256).map(|i| i % 11).collect::<Vec<i64>>());
                    iterations = 20_000;
                    start = Instant::now();
                    for i in 0..iterations {
                        black_box($module::blocked_sentence(
                            black_box(i64::from(i % 4)), black_box(&kinds), black_box(&counts),
                        ));
                    }
                }
                "blocker_sentence-tiny" => {
                    iterations = 1_000_000;
                    start = Instant::now();
                    for i in 0..iterations {
                        black_box($module::blocker_sentence(
                            black_box(i64::from(i % 7)), black_box(i64::from(i % 100)),
                        ));
                    }
                }
                _ => panic!("unknown cell {cell}"),
            }
            start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations)
        }
    };
}

fn hand_ints(v: &Vec<i64>) -> Vec<i64> { v.clone() }
@INTSIMPL@

lane!(hand, hand_case, hand_bench, hand_ints);
lane!(sol, pruv_case, pruv_bench, sol_ints);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        let bench = match args[2].as_str() {
            "hand" => hand_bench,
            "pruv" => pruv_bench,
            _ => panic!("unknown lane"),
        };
        let ns = bench(&args[3]);
        println!("{} {}", ns, peak_kib());
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", hand_case(&line), pruv_case(&line));
    }
}
