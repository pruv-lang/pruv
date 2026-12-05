#[path = "hand/installlog.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitWhitespace;
use std::time::Instant;

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

trait TextResult {
    fn bytes(&self) -> &[u8];
}

impl TextResult for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(pruv_llvm)]
impl TextResult for solution::pruv_owned::PruvOwned<u8> {
    fn bytes(&self) -> &[u8] { self.as_slice() }
}

fn text(input: &mut SplitWhitespace<'_>) -> String {
    let word = input.next().unwrap();
    if word == "-" { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    String::from_utf8((0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn int(input: &mut SplitWhitespace<'_>) -> i64 {
    input.next().unwrap().parse().unwrap()
}

fn timed<T>(repeats: usize, mut call: impl FnMut() -> T) -> T {
    let start = Instant::now();
    for _ in 1..repeats { black_box(call()); }
    let value = black_box(call());
    if repeats > 0 {
        eprintln!("{}", start.elapsed().as_secs_f64() * 1e9 / repeats as f64);
    }
    value
}

macro_rules! dispatch {
    ($lane:ident, $input:ident, $repeats:ident, $op:ident) => {{
        match $op {
            "phase" => {
                let phase = int(&mut $input);
                let update = int(&mut $input) != 0;
                let waiting = int(&mut $input);
                hex($lane::phase_label_code(phase, update, waiting).to_string().as_bytes())
            }
            "unescape" | "readable" => {
                let value = text(&mut $input);
                if $op == "unescape" {
                    hex(timed($repeats, || $lane::unescape_clixml(black_box(&value))).bytes())
                } else {
                    hex(timed($repeats, || $lane::readable_tail(black_box(&value))).bytes())
                }
            }
            "install" => {
                let note = int(&mut $input) != 0;
                let body = int(&mut $input) != 0;
                let body_text = text(&mut $input);
                let note_text = text(&mut $input);
                let main = text(&mut $input);
                hex($lane::install_tail(note, body, &body_text, &note_text, &main).bytes())
            }
            "searched" => {
                let fallback = text(&mut $input);
                let count = int(&mut $input);
                let parts: Vec<_> = (0..count).map(|_| text(&mut $input)).collect();
                hex($lane::searched_text(&parts, &fallback).bytes())
            }
            _ => panic!("unknown operation: {}", $op),
        }
    }};
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let repeats = args.next().map_or(0, |n| n.parse().unwrap());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut input = line.split_whitespace();
        let op = input.next().unwrap();
        let result = match lane.as_str() {
            "hand" => dispatch!(hand, input, repeats, op),
            #[cfg(not(hand_only))]
            "pruv" => dispatch!(solution, input, repeats, op),
            _ => panic!("unknown lane: {lane}"),
        };
        println!("{result}");
    }
}
