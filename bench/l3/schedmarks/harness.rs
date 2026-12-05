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
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn column<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.num()).map(|_| read(self)).collect()
    }
}

fn json(values: &[i64]) -> String {
    format!("[{}]", values.iter().map(i64::to_string).collect::<Vec<_>>().join(","))
}

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let mut a = Args($args);
        let out = match $op {
            "pick" => json($lane::pick(a.flag(), a.flag(), a.flag(), a.flag(), &a.column(Args::num), a.flag(), a.flag()).as_slice()),
            "kind" => json(&[$lane::mark_kind(a.flag(), a.flag())]),
            "marks" => json($lane::group_marks(&a.column(Args::text), &a.column(Args::flag)).as_slice()),
            "linked" => json($lane::group_linked(&a.column(Args::text), &a.column(Args::text), &a.column(Args::flag)).as_slice()),
            _ => panic!("unknown operation"),
        };
        assert!(a.0.next().is_none());
        out
    }};
}

fn cases(lane: &str) {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut args = line.split_ascii_whitespace();
        let op = args.next().unwrap();
        let out = match lane {
            "hand" => dispatch!(hand, op, args),
            "pruv" => dispatch!(pruv, op, args),
            _ => panic!("unknown lane"),
        };
        println!("{out}");
    }
}

fn time<T>(lane: &str, cell: &str, calls: usize, mut run: impl FnMut() -> T) {
    let start = Instant::now();
    for _ in 0..calls {
        black_box(run());
    }
    println!("{lane} {cell} {}", start.elapsed().as_nanos());
}

fn perf(rounds: usize) {
    let ids: Vec<_> = (0..100_000).map(|i| format!("chat-{}", i % 5000)).collect();
    let schedules: Vec<_> = (0..100_000).map(|i| format!("schedule-{}", i % 10_000)).collect();
    let has = vec![true; ids.len()];
    let skip = vec![false; ids.len()];
    let mut runs = [0; 50];
    runs[49] = 1;

    macro_rules! round {
        ($first:ident, $second:ident) => {{
            time(stringify!($first), "group_marks", 1, || $first::group_marks(black_box(&ids), black_box(&has)));
            time(stringify!($second), "group_marks", 1, || $second::group_marks(black_box(&ids), black_box(&has)));
            time(stringify!($first), "group_linked", 1, || $first::group_linked(black_box(&ids), black_box(&schedules), black_box(&skip)));
            time(stringify!($second), "group_linked", 1, || $second::group_linked(black_box(&ids), black_box(&schedules), black_box(&skip)));
            time(stringify!($first), "pick", 100_000, || $first::pick(false, false, false, false, black_box(&runs), false, false));
            time(stringify!($second), "pick", 100_000, || $second::pick(false, false, false, false, black_box(&runs), false, false));
        }};
    }

    for i in 0..rounds {
        if i % 2 == 0 { round!(hand, pruv); } else { round!(pruv, hand); }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("unknown mode"),
    }
}
