#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn word(&mut self) -> &str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn bit(&mut self) -> bool { self.int() == 1 }
    fn ints(&mut self) -> Vec<i64> { (0..self.int()).map(|_| self.int()).collect() }
    fn strings(&mut self) -> Vec<String> { (0..self.int()).map(|_| self.string()).collect() }
    fn string(&mut self) -> String {
        let word = self.word();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
}

fn show(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(" ")
}

macro_rules! scalar {
    ($name:ident($($arg:expr),*)) => {
        (hand::$name($($arg),*).to_string(), pruv::$name($($arg),*).to_string())
    };
}

macro_rules! vector {
    ($name:ident($($arg:expr),*)) => {
        (show(hand::$name($($arg),*).as_slice()), show(pruv::$name($($arg),*).as_slice()))
    };
}

macro_rules! replay_result {
    ($lane:ident, $($arg:expr),*) => {{
        let r = $lane::replay($($arg),*);
        let mut answer = format!("{} {} {}", i64::from(r.header), r.file_lines, i64::from(r.need_rewrite));
        if !r.out.is_empty() {
            answer.push(' ');
            answer.push_str(&show(&r.out));
        }
        answer
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut input = Input(line.split_whitespace());
        let (h, p) = match input.word() {
            "units" => {
                let (url, title) = (input.string(), input.string());
                scalar!(row_units(&url, &title))
            }
            "clip" => {
                let title = input.string();
                scalar!(clip_title(&title))
            }
            "keep" => {
                let units = input.ints();
                let dropped: Vec<_> = (0..units.len()).map(|_| input.bit()).collect();
                vector!(keep_rows(&units, &dropped))
            }
            "expire" => {
                let (cutoff, ats) = (input.int(), input.ints());
                scalar!(expire_count(&ats, cutoff))
            }
            "limit" => {
                let units = input.ints();
                scalar!(limit_drop(&units))
            }
            "replay" => {
                let (cutoff, newline, n) = (input.int(), input.bit(), input.int() as usize);
                let mut kinds = Vec::with_capacity(n);
                let mut ok = Vec::with_capacity(n);
                let mut ids = Vec::with_capacity(n);
                let mut ats = Vec::with_capacity(n);
                for _ in 0..n {
                    kinds.push(input.int());
                    ok.push(input.bit());
                    ids.push(input.string());
                    ats.push(input.int());
                }
                (replay_result!(hand, &kinds, &ok, &ids, &ats, cutoff, newline),
                 replay_result!(pruv, &kinds, &ok, &ids, &ats, cutoff, newline))
            }
            "ids" => {
                let (ids, wanted) = (input.strings(), input.strings());
                vector!(remove_by_ids(&ids, &wanted))
            }
            "range" => {
                let (who, range, now, ats) = (input.int(), input.int(), input.int(), input.ints());
                let whos: Vec<_> = (0..ats.len()).map(|_| input.int()).collect();
                vector!(remove_by_range(&whos, &ats, who, range, now))
            }
            "outcome" => {
                let (broken, selected, rewrite, buffered) = (input.bit(), input.int(), input.bit(), input.bit());
                scalar!(remove_outcome(broken, selected, rewrite, buffered))
            }
            other => panic!("unknown operation {other}"),
        };
        assert!(input.0.next().is_none());
        println!("{h}|{p}");
    }
}

#[cfg(not(hand_only))]
fn measure<H, P>(name: &str, rounds: usize, calls: usize, hand: impl Fn() -> H, pruv: impl Fn() -> P) {
    fn sample<T>(calls: usize, f: &impl Fn() -> T) -> f64 {
        let start = Instant::now();
        for _ in 0..calls { black_box(f()); }
        start.elapsed().as_secs_f64() * 1e9 / calls as f64
    }
    for round in 0..rounds {
        let (h, p) = if round % 2 == 0 {
            (sample(calls, &hand), sample(calls, &pruv))
        } else {
            let p = sample(calls, &pruv);
            (sample(calls, &hand), p)
        };
        println!("smoke, loaded {name} hand {h:.1} ns Pruv {p:.1} ns {:.3}x", p / h);
    }
}

#[cfg(not(hand_only))]
fn perf(rounds: usize, calls: usize) {
    for (name, n) in [("replay M", 1000), ("replay L", 10000)] {
        let mut kinds = vec![2; n];
        kinds[0] = 1;
        let ids: Vec<_> = (0..n).map(|i| format!("id-{i}")).collect();
        let ok = vec![true; n];
        let ats = vec![10; n];
        assert_eq!(replay_result!(hand, &kinds, &ok, &ids, &ats, 0, true),
                   replay_result!(pruv, &kinds, &ok, &ids, &ats, 0, true));
        measure(name, rounds, calls,
            || hand::replay(black_box(&kinds), black_box(&ok), black_box(&ids), black_box(&ats), 0, true),
            || pruv::replay(black_box(&kinds), black_box(&ok), black_box(&ids), black_box(&ats), 0, true));
    }
    let units = vec![1024; 10_000];
    assert_eq!(hand::limit_drop(&units), pruv::limit_drop(&units));
    measure("limit_drop L", rounds, calls, || hand::limit_drop(black_box(&units)),
                                         || pruv::limit_drop(black_box(&units)));
    let url = "https://example.test/".repeat(35);
    let title = "길이😀".repeat(45);
    assert_eq!(hand::row_units(&url, &title), pruv::row_units(&url, &title));
    measure("row_units M", rounds, calls, || hand::row_units(black_box(&url), black_box(&title)),
                                         || pruv::row_units(black_box(&url), black_box(&title)));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        other => panic!("unknown mode {other}"),
    }
}
