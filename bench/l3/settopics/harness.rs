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

    fn col<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.num()).map(|_| read(self)).collect()
    }
}

fn packed(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! dispatch {
    ($lane:ident, $line:expr) => {{
        let mut args = Args($line.split_ascii_whitespace());
        let result = match args.0.next().unwrap() {
            "table" => {
                let mut row = vec![$lane::count()];
                for code in 0..row[0] {
                    row.push(i64::from($lane::review(code)));
                    row.push(i64::from($lane::session_only(code)));
                }
                packed(&row)
            }
            "of" => {
                let ids = args.col(Args::text);
                let topics = args.col(Args::num);
                let query = args.text();
                $lane::topic_of_turn(&ids, &topics, &query).to_string()
            }
            "done" => {
                let topic = args.num();
                let topics = args.col(Args::num);
                let completed = args.col(Args::flag);
                let proposals = args.col(Args::num);
                let states = args.col(Args::num);
                let ends = args.col(Args::num);
                let rows = $lane::topic_rows_new(&topics, &completed, &proposals, &states, &ends);
                i64::from($lane::topic_done(&rows, topic))
                    .to_string()
            }
            "view" => {
                let ids = args.col(Args::text);
                let topics = args.col(Args::num);
                let status = args.num();
                let busy = args.flag();
                let assistant = args.flag();
                let from_session = args.flag();
                let done = args.col(Args::num);
                let stored = args.flag();
                let stored_id = args.text();
                let stored_show = args.flag();
                let proposals = args.col(Args::text);
                let states = args.col(Args::num);
                let ends = args.col(Args::num);
                packed($lane::view(&ids, &topics, status, busy, assistant, from_session, &done,
                    stored, &stored_id, stored_show, &proposals, &states, &ends).as_slice())
            }
            entry => panic!("unknown entry: {entry}"),
        };
        assert!(args.0.next().is_none());
        result
    }};
}

fn measure(lane: &str, cell: &str, repeats: usize, mut call: impl FnMut()) {
    time(lane, cell, || {
        for _ in 0..repeats { call(); }
    });
}

fn time(lane: &str, cell: &str, run: impl FnOnce()) {
    let start = Instant::now();
    run();
    println!("smoke {lane} {cell} {}", start.elapsed().as_nanos());
}

fn perf(rounds: usize) {
    let ids: Vec<_> = (0..100_000).map(|i| format!("turn-{i}")).collect();
    let mut topics = vec![-1; ids.len()];
    topics[0] = 0;
    let props = vec![1; 10_000];
    let states = vec![1; props.len()];
    let ends: Vec<i64> = (1..=10_000).collect();
    let short_ids = vec!["a".to_owned(), "b".to_owned()];

    let empty_ids = Vec::new();

    macro_rules! lane {
        ($lane:ident) => {
            measure(stringify!($lane), "topic_of_turn", 10, || {
                black_box($lane::topic_of_turn(black_box(&ids), black_box(&topics),
                    black_box("turn-99999")));
            });
            time(stringify!($lane), "topic_done", || {
                let rows = $lane::topic_rows_new(&[], &[], black_box(&props),
                    black_box(&states), black_box(&ends));
                for _ in 0..10 {
                    black_box($lane::topic_done(black_box(&rows), black_box(1)));
                }
            });
            measure(stringify!($lane), "view", 10_000, || {
                black_box($lane::view(black_box(&short_ids), black_box(&[0, -1]), 0, false,
                    true, true, black_box(&[0, 5]), false, "", false, &empty_ids, &[], &[]));
            });
        };
    }
    for round in 0..rounds {
        if round % 2 == 0 { lane!(hand); lane!(pruv); }
        else { lane!(pruv); lane!(hand); }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                println!("{}|{}", dispatch!(hand, line), dispatch!(pruv, line));
            }
        }
        Some("perf") => perf(args.next().unwrap().parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
