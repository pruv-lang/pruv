#[path = "hand/diffpatch.rs"]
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


fn array<T>(input: &mut SplitWhitespace<'_>, read: impl Fn(&mut SplitWhitespace<'_>) -> T) -> Vec<T> {
    let count = int(input);
    (0..count).map(|_| read(input)).collect()
}

macro_rules! dispatch {
    ($lane:ident, $input:ident, $repeats:ident, $op:ident) => {{
        match $op {
            "size" => {
                let stamp = text(&mut $input);
                let unstaged = int(&mut $input) != 0;
                hex($lane::work_file_size(&stamp, unstaged).to_string().as_bytes())
            }
            "diff" | "clamp" => {
                let label = text(&mut $input);
                let old = text(&mut $input);
                let before = text(&mut $input);
                let after = text(&mut $input);
                let note = text(&mut $input);
                let from_a = array(&mut $input, int);
                let to_a = array(&mut $input, int);
                let from_b = array(&mut $input, int);
                let to_b = array(&mut $input, int);
                let value = timed($repeats, || $lane::unified_diff(
                    black_box(&label), black_box(&old), black_box(&before), black_box(&after),
                    black_box(&from_a), black_box(&to_a), black_box(&from_b), black_box(&to_b),
                    black_box(&note),
                ));
                hex(value.bytes())
            }
            "files" => {
                let folder = text(&mut $input);
                let title = text(&mut $input);
                let paths = array(&mut $input, text);
                let counted = array(&mut $input, |input| int(input) != 0);
                let added = array(&mut $input, int);
                let removed = array(&mut $input, int);
                let value = timed($repeats, || $lane::turn_files_md(
                    black_box(&folder), black_box(&paths), black_box(&counted),
                    black_box(&added), black_box(&removed), black_box(&title),
                ));
                hex(value.bytes())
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
        assert!(input.next().is_none(), "extra input");
        println!("{result}");
    }
}
