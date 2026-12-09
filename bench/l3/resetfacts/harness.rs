#![allow(dead_code)]

#[path = "hand/resetfacts.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{BufRead, BufReader};
use std::time::Instant;

fn decode(word: &str) -> String {
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

trait TextBytes {
    fn text_bytes(&self) -> &[u8];
}

impl TextBytes for String {
    fn text_bytes(&self) -> &[u8] { self.as_bytes() }
}

// @LLVM_TEXT_BYTES@
fn sol_ints(values: &[i64]) -> Vec<i64> { values.to_vec() }

fn encode(text: &impl TextBytes) -> String {
    let bytes = text.text_bytes();
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

struct Words<'a>(std::str::SplitAsciiWhitespace<'a>);

impl<'a> Words<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn text(&mut self) -> String { decode(self.word()) }
}

#[derive(Default)]
struct Facts {
    ko: bool,
    with_balance: bool,
    near: bool,
    diff_ms: i64,
    account: String,
    has_original: bool,
    original: String,
    count: String,
    expiry: String,
    unlimited: bool,
    has_credits: bool,
    balance: String,
    minutes: Vec<i64>,
    scopes: Vec<i64>,
    ranks: Vec<i64>,
    has_labels: Vec<i64>,
    labels: Vec<String>,
    ids: Vec<String>,
    percents: Vec<String>,
    resets: Vec<String>,
}

impl Facts {
    fn parse(words: &mut Words<'_>) -> Self {
        let mut facts = Self {
            ko: words.flag(),
            with_balance: words.flag(),
            near: words.flag(),
            diff_ms: words.int(),
            account: words.text(),
            has_original: words.flag(),
            original: words.text(),
            count: words.text(),
            expiry: words.text(),
            unlimited: words.flag(),
            has_credits: words.flag(),
            balance: words.text(),
            ..Self::default()
        };
        for _ in 0..words.int() {
            facts.minutes.push(words.int());
            facts.scopes.push(words.int());
            facts.ranks.push(words.int());
            facts.has_labels.push(words.int());
            facts.labels.push(words.text());
            facts.ids.push(words.text());
            facts.percents.push(words.text());
            facts.resets.push(words.text());
        }
        facts
    }
}

fn hand_ints(values: &[i64]) -> Vec<i64> { values.to_vec() }

macro_rules! facts_runner {
    ($lane:ident, $ints:ident, $facts:expr) => {{
        let f = $facts;
        let minutes = $ints(&f.minutes);
        let scopes = $ints(&f.scopes);
        let ranks = $ints(&f.ranks);
        let has_labels = $ints(&f.has_labels);
        move || {
            let f = black_box(f);
            $lane::facts_text(
                f.ko, f.with_balance, f.near, f.diff_ms, &f.account, f.has_original, &f.original,
                &f.count, &f.expiry, f.unlimited, f.has_credits, &f.balance,
                black_box(&minutes), black_box(&scopes), black_box(&ranks), black_box(&has_labels),
                &f.labels, &f.ids, &f.percents, &f.resets,
            )
        }
    }};
}

macro_rules! dispatch {
    ($lane:ident, $ints:ident, $line:expr) => {{
        let mut words = Words($line.split_ascii_whitespace());
        match words.word() {
            "window" => {
                let ko = words.flag();
                let minutes = words.int();
                let has_label = words.flag();
                let label = words.text();
                let id = words.text();
                encode(&$lane::window_name(minutes, &label, has_label, &id, ko))
            }
            "facts" => {
                let facts = Facts::parse(&mut words);
                let render = facts_runner!($lane, $ints, &facts);
                encode(&render())
            }
            op => panic!("unknown operation {op}"),
        }
    }};
}

fn time_cell<T: TextBytes>(name: &str, rounds: usize, render: impl Fn() -> T) {
    let start = Instant::now();
    let mut checksum = 0usize;
    for _ in 0..rounds * 1000 {
        let value = black_box(render());
        checksum = checksum.wrapping_add(value.text_bytes().len());
    }
    println!("{name} {:?} checksum={checksum}", start.elapsed());
}

fn sample(n: usize, with_balance: bool) -> Facts {
    Facts {
        ko: with_balance,
        with_balance,
        near: true,
        diff_ms: 5_400_000,
        account: "Example account".into(),
        count: "2".into(),
        expiry: "2026-01-02 12:00".into(),
        balance: "1,200".into(),
        minutes: (0..n).map(|i| [10080, 300, 1440, 120][i % 4]).collect(),
        scopes: vec![0; n],
        ranks: (0..n as i64).collect(),
        has_labels: vec![0; n],
        labels: vec![String::new(); n],
        ids: (0..n).map(|i| format!("limit-{i}")).collect(),
        percents: (0..n).map(|i| format!("{i}.5")).collect(),
        resets: vec!["2026-01-01 01:30".into(); n],
        ..Facts::default()
    }
}

macro_rules! perf {
    ($lane:ident, $ints:ident, $rounds:expr, $large:expr, $medium:expr) => {{
        time_cell(concat!(stringify!($lane), " facts_text L"), $rounds,
            facts_runner!($lane, $ints, $large));
        time_cell(concat!(stringify!($lane), " facts_text with_balance M"), $rounds,
            facts_runner!($lane, $ints, $medium));
        time_cell(concat!(stringify!($lane), " window_name tiny"), $rounds,
            || $lane::window_name(black_box(300), "", false, "limit", black_box(false)));
    }};
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] == "perf" {
        let rounds = args[2].parse().unwrap();
        let large = sample(8, false);
        let medium = sample(4, true);
        perf!(hand, hand_ints, rounds, &large, &medium);
        #[cfg(not(hand_only))]
        perf!(sol, sol_ints, rounds, &large, &medium);
        return;
    }
    let reader = BufReader::new(std::fs::File::open(&args[2]).unwrap());
    for line in reader.lines() {
        let line = line.unwrap();
        let output = match args[1].as_str() {
            "hand" => dispatch!(hand, hand_ints, line),
            #[cfg(not(hand_only))]
            "pruv" => dispatch!(sol, sol_ints, line),
            lane => panic!("unknown lane {lane}"),
        };
        println!("{output}");
    }
}
