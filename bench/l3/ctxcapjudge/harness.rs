#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitAsciiWhitespace;
use std::time::Instant;

struct Args<'a>(SplitAsciiWhitespace<'a>);

impl Args<'_> {
    fn num(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.num() != 0
    }

    fn text(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
            .collect();
        String::from_utf8(bytes).unwrap()
    }

    fn column<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.num()).map(|_| read(self)).collect()
    }
}

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let mut a = Args($args);
        let output = match $op {
            "context_cap_tokens" => $lane::context_cap_tokens(),
            "auto_compact_default" => $lane::auto_compact_default(),
            "legacy_percent_0" => $lane::legacy_percent_0(),
            "legacy_tokens_0" => $lane::legacy_tokens_0(),
            "legacy_percent_1" => $lane::legacy_percent_1(),
            "legacy_tokens_1" => $lane::legacy_tokens_1(),
            "effective" => $lane::effective(a.flag(), a.num()),
            "to_phone" => $lane::to_phone(a.flag(), a.num()),
            "from_phone" => $lane::from_phone(a.flag(), a.num()),
            "of_request" => $lane::of_request(a.flag(), a.flag(), a.num()),
            "context_level" => $lane::context_level(a.num(), a.flag(), a.num()),
            "last_exec" => $lane::last_exec(&a.column(Args::num)),
            "last_max" => $lane::last_max(&a.column(Args::num), &a.column(Args::num), &a.column(Args::num)),
            "compacted_already" => i64::from($lane::compacted_already(
                &a.column(Args::text), &a.column(Args::num), &a.column(Args::text),
                &a.column(Args::num), &a.text(), &a.text(),
            )),
            "at_cap" => i64::from($lane::at_cap(a.flag(), a.flag(), a.flag(), a.flag(), a.flag())),
            "after_compaction" => i64::from($lane::after_compaction(
                a.flag(), a.flag(), a.flag(), a.flag(), a.flag(), a.flag(), a.flag(),
            )),
            "cap_fast_reject" => i64::from($lane::cap_fast_reject(
                a.flag(), a.flag(), a.num(), a.flag(), &a.column(Args::text),
                &a.column(Args::num), &a.text(),
            )),
            "cap_full" => i64::from($lane::cap_full(a.flag(), a.num())),
            "drain_code" => $lane::drain_code(a.flag(), a.flag()),
            op => panic!("Unknown operation: {op}"),
        };
        assert!(a.0.next().is_none(), "unexpected fixture arguments");
        output
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_ascii_whitespace();
        let op = words.next().unwrap();
        println!("{}|{}", dispatch!(hand, op, words.clone()), dispatch!(pruv, op, words));
    }
}

fn time(lane: &str, cell: &str, call: impl FnOnce()) {
    let start = Instant::now();
    call();
    println!("perf {lane} {cell} {}", start.elapsed().as_nanos());
}

fn perf(rounds: usize) {
    let threads = vec!["thread-0".to_owned(); 100_000];
    let after_ids = vec!["turn-00".to_owned(); threads.len()];
    let not_summary = vec![1; threads.len()];
    let auto_failed = vec![0; threads.len()];
    let rec_after = vec!["turn-00".to_owned(); 10_000];
    let rec_completed = vec![1; rec_after.len()];

    macro_rules! lane {
        ($module:ident) => {{
            let name = stringify!($module);
            time(name, "compacted_already", || {
                assert!(!black_box($module::compacted_already(
                    black_box(&threads), black_box(&not_summary), black_box(&after_ids),
                    black_box(&auto_failed), black_box("thread-1"), black_box("turn-01"),
                )));
            });
            time(name, "cap_fast_reject", || {
                assert!(black_box($module::cap_fast_reject(
                    black_box(true), black_box(true), black_box(249999), black_box(true),
                    black_box(&rec_after), black_box(&rec_completed), black_box("turn-01"),
                )));
            });
            time(name, "context_level", || {
                for i in 0..1_000_000 {
                    black_box($module::context_level(black_box(i % 300001), black_box(true), black_box(150000)));
                }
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
        "perf" => perf(args[2].parse().unwrap()),
        other => panic!("Unknown mode: {other}"),
    }
}
