#![allow(dead_code, unused_variables, unused_parens)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod solution;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn hex(text: &[u8]) -> String {
    if text.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in text { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn numbers(values: &[i64]) -> String {
    if values.is_empty() { return "-".into(); }
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn word(&mut self) -> &str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() == 1 }
    fn text(&mut self) -> String {
        let word = self.word();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|at| u8::from_str_radix(&word[at..at + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn texts(&mut self) -> Vec<String> {
        let n = self.int();
        (0..n).map(|_| self.text()).collect()
    }
    fn ints(&mut self) -> Vec<i64> {
        let word = self.word();
        if word == "-" { return Vec::new(); }
        word.split(',').map(|v| v.parse().unwrap()).collect()
    }
}

trait NoteBytes {
    fn note_bytes(&self) -> &[u8];
}

impl NoteBytes for String {
    fn note_bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(all(not(hand_only), llvm))]
impl NoteBytes for solution::pruv_owned::PruvOwned<u8> {
    fn note_bytes(&self) -> &[u8] {
        let bytes = self.as_slice();
        std::str::from_utf8(bytes).unwrap();
        bytes
    }
}

const WIRE_KEYS: [&str; 13] = [
    "otherSession", "shared", "later", "mixed", "unconfirmed", "outside",
    "changed", "overlap", "broken", "branchExcluded", "unknown", "otherSessionNamed", "sharedNamed",
];

macro_rules! dispatch {
    ($port:ident, $line:expr) => {{
        use $port as p;
        let mut input = Input($line.split_whitespace());
        let result = match input.word() {
            "dirty" => {
                let (paths, kinds, untracked) = (input.texts(), input.ints(), input.ints());
                let (m, a, d, conflict, u, files) = p::dirty_kinds(&paths, &kinds, &untracked);
                let counts = [m, a, d, conflict, u, files];
                format!("{}:{}", numbers(&counts), numbers(p::dirty_chips(&counts).as_slice()))
            }
            "reason" => {
                let (code, title, has_title, untitled) = (input.int(), input.text(), input.flag(), input.flag());
                let note = p::reason_note(code, &title, has_title);
                let wire = p::reason_wire_code(code, has_title, untitled) as usize;
                let args = if wire >= 11 { hex(title.as_bytes()) } else { "~".into() };
                format!("{}:wireWork.restore.protect.{}:{args}", hex(note.note_bytes()), WIRE_KEYS[wire])
            }
            "protect" => {
                let (codes, titles, has_title, untitled) = (input.ints(), input.texts(), input.ints(), input.ints());
                let order = p::protect_order(&codes);
                let note = p::protect_note(&codes, &titles, &has_title, &untitled);
                format!("{}:{}", numbers(order.as_slice()), hex(note.note_bytes()))
            }
            "excluded" => p::excluded_at(&input.texts(), &input.text()).to_string(),
            "safe" => i64::from(p::safe_parts_ok(&input.text(), input.flag())).to_string(),
            op => panic!("unknown operation {op}"),
        };
        assert!(input.0.next().is_none());
        result
    }};
}

struct Perf {
    paths: Vec<String>,
    kinds: Vec<i64>,
    untracked: Vec<i64>,
    codes: Vec<i64>,
    titles: Vec<String>,
    flags: Vec<i64>,
    excluded: Vec<String>,
    path: String,
    needle: String,
}

impl Perf {
    fn new(cell: &str) -> Self {
        let n = if cell.ends_with("-L") { 8192 } else { 128 };
        Self {
            paths: (0..n).map(|i| format!("작업/파일{}", i % (n / 2))).collect(),
            kinds: (0..n).map(|i| i % 4).collect(),
            untracked: (0..n).map(|i| i64::from(i % 7 == 0)).collect(),
            codes: (0..11).rev().collect(),
            titles: (0..11).map(|i| format!("대화 {i}")).collect(),
            flags: vec![1; 11],
            excluded: (0..n).map(|i| format!("작업/파일{i}/")).collect(),
            path: "작업/하위/😀/".repeat(32) + "끝",
            needle: format!("작업/파일{}/하위", n - 1),
        }
    }
}

macro_rules! perf {
    ($port:ident, $cell:expr, $data:expr) => {{
        use $port as p;
        match $cell {
            "dirty_kinds-M" | "dirty_kinds-L" => { black_box(p::dirty_kinds(&$data.paths, &$data.kinds, &$data.untracked)); }
            "protect_note-M" => { black_box(p::protect_note(&$data.codes, &$data.titles, &$data.flags, &$data.flags)); }
            "excluded_at-L" => { black_box(p::excluded_at(&$data.excluded, &$data.needle)); }
            "safe_parts_ok-M" => { black_box(p::safe_parts_ok(&$data.path, false)); }
            _ => panic!("unknown cell"),
        }
    }};
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        let cell = args[3].as_str();
        let data = Perf::new(cell);
        let rounds = if cell.ends_with("-L") { 200 } else { 5000 };
        let start = Instant::now();
        for _ in 0..rounds {
            if args[2] == "hand" { perf!(hand, cell, black_box(&data)); }
            #[cfg(not(hand_only))]
            if args[2] == "pruv" { perf!(solution, cell, black_box(&data)); }
        }
        println!("{}", start.elapsed().as_secs_f64() * 1e9 / f64::from(rounds));
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let hand = dispatch!(hand, &line);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{hand}|{}", dispatch!(solution, &line));
    }
}
