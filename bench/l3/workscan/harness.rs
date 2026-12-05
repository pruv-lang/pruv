#![allow(dead_code, unused_variables)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod solution;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn unhex(word: &str) -> String {
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".into(); }
    let mut out = String::with_capacity(2 * text.len());
    for byte in text.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn format_vec(numbers: &[i64]) -> String {
    if numbers.is_empty() { return "-".into(); }
    numbers.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() == 1 }
    fn text(&mut self) -> String { unhex(self.word()) }
    fn ints(&mut self) -> Vec<i64> {
        let value = self.word();
        if value == "-" { Vec::new() } else { value.split(',').map(|v| v.parse().unwrap()).collect() }
    }
}

// Both lanes receive the same host representations and the same formatting.
macro_rules! call {
    ($port:ident, $line:expr) => {{
        use $port as p;
        let mut input = Input($line.split_whitespace());
        let op = input.word();
        let out = match op {
            "sample_newest" => p::sample_newest().to_string(),
            "codex_scan_ms" => p::codex_scan_ms().to_string(),
            "codex_page" => p::codex_page().to_string(),
            "codex_head_bytes" => p::codex_head_bytes().to_string(),
            "fallback" => i64::from(p::codex_fallback_code(&input.text())).to_string(),
            "claude" => i64::from(p::claude_human(input.flag(), &input.text())).to_string(),
            "auto" => i64::from(p::codex_automated(input.flag(), &input.text(), input.int(), &input.text())).to_string(),
            "server" => i64::from(p::server_thread_keep(input.flag(), input.flag(), &input.text(), input.flag(), &input.text())).to_string(),
            "rollout" => i64::from(p::rollout_keep(input.flag(), &input.text(), input.flag(), &input.text())).to_string(),
            "meta" => i64::from(p::is_session_meta(&input.text())).to_string(),
            "object" => i64::from(p::source_is_object(&input.text())).to_string(),
            "field" => match p::head_field(&input.text(), &input.text()) {
                Some(value) => format!("some:{}", hex(&value)),
                None => "none".into(),
            },
            "share" => format_vec(p::share_out(input.int(), &input.ints()).as_slice()),
            "newest" => {
                let mut times = input.ints();
                let mut ids = input.ints();
                let count = input.int();
                let count = p::keep_newest(&mut times, &mut ids, count, input.int(), input.int());
                let count = usize::try_from(count).unwrap();
                format!("{}/{}", format_vec(&times[..count]), format_vec(&ids[..count]))
            }
            "sample" | "tally" | "open" => {
                let n = input.int();
                let folders = (0..n).map(|_| input.text()).collect::<Vec<_>>();
                let selected = input.ints();
                let times = input.ints();
                format_vec((match op {
                    "sample" => {
                        let human = input.ints();
                        p::add_sampled(input.int(), input.int(), &selected, &folders, &human, &times)
                    }
                    "tally" => p::tally_rows(&folders, &selected, &input.ints(), &input.ints(), &times),
                    _ => p::opencode_rows(&folders, &selected, &times),
                }).as_slice())
            }
            _ => panic!("unknown operation {op}"),
        };
        assert!(input.0.next().is_none(), "extra case input");
        out
    }};
}

fn time(repeats: u32, mut body: impl FnMut()) -> f64 {
    body();
    let start = Instant::now();
    for _ in 0..repeats { body(); }
    start.elapsed().as_nanos() as f64 / f64::from(repeats)
}

macro_rules! perf {
    ($port:ident, $cell:expr) => {{
        use $port as p;
        match $cell {
            "add_sampled-M" | "tally_rows-L" => {
                let (n, group_count) = if $cell == "add_sampled-M" { (4096, 64) } else { (100000, 1000) };
                let folders = (0..n).map(|i| format!("/folder/{}", i % group_count)).collect::<Vec<_>>();
                let flags = (0..n).map(|i| i % 2).collect::<Vec<i64>>();
                let times = (0..n).collect::<Vec<i64>>();
                let assigned = vec![1; n as usize];
                if $cell == "add_sampled-M" {
                    time(100, || {
                        black_box(p::add_sampled(5000, 800, black_box(&assigned), black_box(&folders), black_box(&flags), black_box(&times)));
                    })
                } else {
                    time(20, || {
                        black_box(p::tally_rows(black_box(&folders), black_box(&flags), black_box(&flags), black_box(&assigned), black_box(&times)));
                    })
                }
            }
            "head_field-M" => {
                let head = format!("{}\"id\":\"value\"", " ".repeat(16372));
                time(1000, || { black_box(p::head_field(black_box(&head), black_box("id"))); })
            }
            "share_out-M" => {
                let weights = (0..1024).map(|i| i % 61).collect::<Vec<i64>>();
                time(1000, || { black_box(p::share_out(black_box(10000), black_box(&weights))); })
            }
            _ => panic!("invalid perf cell"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.len() > 1 {
        assert_eq!(args[1], "bench");
        let ns = match args[2].as_str() {
            "hand" => perf!(hand, args[3].as_str()),
            #[cfg(not(hand_only))]
            "pruv" => perf!(solution, args[3].as_str()),
            _ => panic!("invalid lane"),
        };
        println!("{ns}");
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let hand = call!(hand, line);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{hand}|{}", call!(solution, line));
    }
}
