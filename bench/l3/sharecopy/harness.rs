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
    fn bytes(&mut self) -> Vec<u8> {
        let word = self.word();
        if word == "-" { return Vec::new(); }
        (0..word.len()).step_by(2)
            .map(|at| u8::from_str_radix(&word[at..at + 2], 16).unwrap()).collect()
    }
    fn text(&mut self) -> String {
        String::from_utf8(self.bytes()).unwrap()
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


fn texts(values: &[String]) -> String {
    let mut out = values.len().to_string();
    for value in values {
        write!(out, " {}", hex(value.as_bytes())).unwrap();
    }
    out
}

fn flags(input: &mut Input<'_>) -> Vec<bool> {
    input.ints().into_iter().map(|flag| flag == 1).collect()
}

macro_rules! bools {
    (hand, $values:expr) => { $values };
    (solution, $values:expr) => {{
        #[cfg(llvm)]
        let values = solution::pruv_owned::PruvOwned::from_slice(&$values);
        #[cfg(not(llvm))]
        let values = $values;
        values
    }};
}

macro_rules! counts {
    ($value:expr) => {{
        let value = $value;
        numbers(&[value.secrets, value.emails, value.paths])
    }};
}

macro_rules! read_counts {
    ($port:ident, $input:ident) => {
        $port::Redactions { secrets: $input.int(), emails: $input.int(), paths: $input.int() }
    };
}

macro_rules! dispatch {
    ($port:ident, $line:expr) => {{
        use $port as p;
        let mut input = Input($line.split_whitespace());
        let result = match input.word() {
            "share_turn_limit" => p::share_turn_limit().to_string(),
            "share_file_limit" => p::share_file_limit().to_string(),
            "share_text_bytes" => p::share_text_bytes().to_string(),
            "share_image_bytes" => p::share_image_bytes().to_string(),
            "share_total_bytes" => p::share_total_bytes().to_string(),
            "share_path_prefix" => hex(p::share_path_prefix().as_bytes()),
            "share_link" => hex(p::share_link(&input.text(), &input.text(), &input.text()).note_bytes()),
            "image_mime" => p::image_mime(&input.text()).to_string(),
            "pick_turns" => {
                let wanted = input.texts();
                let ids = input.texts();
                let done = bools!($port, flags(&mut input));
                numbers(p::pick_turns(&wanted, &ids, &done).as_slice())
            }
            "base_name" => hex(p::base_name(&input.text()).note_bytes()),
            "base_names" => texts(&p::base_names(&input.texts())),
            "add_counts" => counts!(p::add_counts(read_counts!($port, input), read_counts!($port, input))),
            "mask_lines" => {
                let lines = input.texts();
                let home = input.text();
                texts(&p::mask_lines(&lines, &home))
            }
            "list_counts" => {
                let lines = input.texts();
                let home = input.text();
                counts!(p::list_counts(&lines, &home))
            }
            "redact_text" => hex(p::redact_text(&input.text(), &input.text()).note_bytes()),
            "redact_counts" => counts!(p::redact_counts(&input.text(), &input.text())),
            "prompt_counts" => counts!(p::prompt_counts(&input.text(), &input.text(), &input.text(), &input.text())),
            "has_report" => {
                let (v, u, r) = (input.texts(), input.texts(), input.texts());
                i64::from(p::has_report(&v, &u, &r)).to_string()
            }
            "report_counts" => {
                let (v, u, r, home) = (input.texts(), input.texts(), input.texts(), input.text());
                counts!(p::report_counts(&v, &u, &r, &home))
            }
            "report_text" => {
                let (v, u, r) = (input.texts(), input.texts(), input.texts());
                let (hv, hu, hr) = (input.text(), input.text(), input.text());
                hex(p::report_text(&v, &u, &r, &hv, &hu, &hr).note_bytes())
            }
            "has_nul" => i64::from(p::has_nul(&input.bytes())).to_string(),
            "first_files" => {
                let (ids, paths) = (input.texts(), input.texts());
                numbers(p::first_files(&ids, &paths).as_slice())
            }
            "find_turn" => p::find_turn(&input.texts(), &input.text()).to_string(),
            "in_result" => {
                let (path, paths, changes) = (input.text(), input.texts(), input.texts());
                let deleted = bools!($port, flags(&mut input));
                let ck = input.texts();
                let ck_deleted = bools!($port, flags(&mut input));
                i64::from(p::in_result(&path, &paths, &changes, &deleted, &ck, &ck_deleted)).to_string()
            }
            "pre_gate" => p::pre_gate(input.int(), input.int(), input.flag(), input.flag(), input.flag()).to_string(),
            "body_gate" => p::body_gate(input.flag(), input.int(), input.flag(), input.flag()).to_string(),
            "total_gate" => p::total_gate(input.int(), input.int(), input.int(), input.int()).to_string(),
            op => panic!("unknown operation {op}"),
        };
        assert!(input.0.next().is_none());
        result
    }};
}

macro_rules! bench_lane {
    ($port:ident, $cell:expr, $rounds:expr, $ids:expr, $wanted:expr, $flags:expr) => {{
        use $port as p;
        let done = bools!($port, $flags);
        let check = || {
            match black_box($cell) {
                "pick_turns-L" => {
                    let result = p::pick_turns(black_box($wanted), black_box($ids), black_box(&done));
                    let result = result.as_slice();
                    (result.len() as u64).wrapping_mul(31) ^ result.last().copied().unwrap_or(-1) as u64
                }
                "report_text-M" | "report_text-L" => {
                    let lines = black_box($ids);
                    checksum(p::report_text(lines, lines, lines, "Verified", "Unverified", "Remaining").note_bytes())
                }
                "share_link" => checksum(p::share_link(black_box("https://lair///"), "id", "key").note_bytes()),
                "file_gate" => {
                    let (counted, index, foreign, in_result, spot) = black_box((19, 0, false, true, true));
                    let (image, bytes, nul, utf8) = black_box((false, 524288, false, true));
                    let (size, raw_size, grow, raw_grow) = black_box((8388607, 8388607, 1, 2));
                    p::pre_gate(counted, index, foreign, in_result, spot) as u64
                        + 10 * p::body_gate(image, bytes, nul, utf8) as u64
                        + 100 * p::total_gate(size, raw_size, grow, raw_grow) as u64
                }
                _ => panic!("unknown cell"),
            }
        };
        let mut sum = 0u64;
        let start = Instant::now();
        for _ in 0..$rounds {
            sum = sum.wrapping_add(black_box(check()));
        }
        println!("{} {}", start.elapsed().as_secs_f64() * 1e9 / f64::from($rounds), sum);
    }};
}

fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0u64, |sum, &byte| sum.wrapping_mul(31).wrapping_add(u64::from(byte)))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        let cell = args[3].as_str();
        let n = if cell.ends_with("-L") { 8192 } else { 128 };
        let ids: Vec<String> = (0..n).map(|i| format!("{}-{i:06}", "작업/😀/".repeat(10))).collect();
        let wanted: Vec<String> = ids.iter().step_by(2).cloned().collect();
        let flags: Vec<bool> = (0..n).map(|i| i % 3 != 0).collect();
        let rounds = if cell.ends_with("-L") { 100 } else { 5000 };
        if args[2] == "hand" { bench_lane!(hand, cell, rounds, &ids, &wanted, flags.clone()); }
        #[cfg(not(hand_only))]
        if args[2] == "pruv" { bench_lane!(solution, cell, rounds, &ids, &wanted, flags.clone()); }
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
