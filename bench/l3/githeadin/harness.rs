#![allow(dead_code)]
#[path = "hand/githeadin.rs"]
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
    fn bytes(&self) -> &[u8];
}

impl TextBytes for str {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}

impl TextBytes for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}

// @LLVM_TEXT_BYTES@

fn encode(text: &(impl TextBytes + ?Sized)) -> String {
    let bytes = text.bytes();
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn flag(word: &str) -> bool { word == "1" }

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let a = $args;
        match $op {
            "limits" => format!("{} {}", $lane::max_depth(), $lane::gitfile_cap()),
            "walk" => $lane::walk_step(a[0].parse().unwrap(), a[1].parse().unwrap(), a[2].parse().unwrap()).to_string(),
            "gitfile" => {
                let span = $lane::gitfile_line(&decode(a[0]));
                format!("{} {} {}", span.kind, span.start, span.end)
            }
            "worktree" => u8::from($lane::is_worktree_gitdir(&decode(a[0]))).to_string(),
            "absolute" => u8::from($lane::is_absolute(&decode(a[1]), flag(a[0]))).to_string(),
            "resolve" => encode(&$lane::resolve_join(&decode(a[1]), &decode(a[2]), flag(a[0]))),
            "head" => {
                let text = decode(a[0]);
                let head = $lane::head_status(&text);
                let offset = head.offset as usize;
                let len = head.len as usize;
                let capture = &text[offset..offset + len];
                let value = if head.kind == 2 { encode(&capture.to_ascii_lowercase()) } else { encode(capture) };
                format!("{} {offset} {len} {value}", head.kind)
            }
            "key" => $lane::key_choice(flag(a[0]), flag(a[1]), flag(a[2]), flag(a[3])).to_string(),
            _ => panic!("unknown operation {}", $op),
        }
    }};
}

macro_rules! perf {
    ($lane:ident, $rounds:expr, $head:expr, $gitfile:expr) => {{
        for cell in ["head_status L", "gitfile_line L", "key_choice tiny"] {
            let start = Instant::now();
            let mut checksum = 0;
            for _ in 0..$rounds * 1000 {
                checksum += match cell {
                    "head_status L" => black_box($lane::head_status(black_box($head))).kind as usize,
                    "gitfile_line L" => black_box($lane::gitfile_line(black_box($gitfile))).kind as usize,
                    _ => black_box($lane::key_choice(black_box(true), false, true, false)) as usize,
                };
            }
            println!("{} {cell} {:?} checksum={checksum}", stringify!($lane), start.elapsed());
        }
    }};
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] == "perf" {
        let rounds: usize = args[2].parse().unwrap();
        let head = " ".repeat(984) + &"A".repeat(40) + &" ".repeat(64512);
        let gitfile = "x".repeat(65526) + "\ngitdir: x";
        perf!(hand, rounds, head.as_str(), gitfile.as_str());
        #[cfg(not(hand_only))]
        perf!(sol, rounds, head.as_str(), gitfile.as_str());
        return;
    }
    let reader = BufReader::new(std::fs::File::open(&args[2]).unwrap());
    for line in reader.lines() {
        let line = line.unwrap();
        let parts: Vec<_> = line.split_ascii_whitespace().collect();
        let op = parts[0];
        let input = &parts[1..];
        let result = match args[1].as_str() {
            "hand" => dispatch!(hand, op, input),
            #[cfg(not(hand_only))]
            "pruv" => dispatch!(sol, op, input),
            _ => panic!("unknown lane {}", args[1]),
        };
        println!("{result}");
    }
}
