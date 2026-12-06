#![allow(dead_code)]
#[path = "hand/keptpathin.rs"]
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

impl TextBytes for str {
    fn text_bytes(&self) -> &[u8] { self.as_bytes() }
}

impl TextBytes for String {
    fn text_bytes(&self) -> &[u8] { self.as_bytes() }
}

// @LLVM_TEXT_BYTES@

fn encode(text: &(impl TextBytes + ?Sized)) -> String {
    let bytes = text.text_bytes();
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn flag(word: &str) -> bool { word == "1" }

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let a = $args;
        match $op {
            "limits" => format!("{} {}", $lane::path_limit(), $lane::turn_limit()),
            "walk" => {
                let facts: Vec<i64> = a.iter().map(|word| word.parse().unwrap()).collect();
                $lane::walk_code(&facts).to_string()
            }
            "id" => u8::from($lane::safe_id_ok(&decode(a[0]))).to_string(),
            "blob" => u8::from($lane::blob_ok(&decode(a[0]))).to_string(),
            "uuid" => u8::from($lane::uuid_ok(&decode(a[0]))).to_string(),
            "relative" => encode(&$lane::relative_path(&decode(a[0]), &decode(a[1]), flag(a[2]))),
            "below" => u8::from($lane::strictly_below(&decode(a[0]), flag(a[1]))).to_string(),
            "path-limit" => u8::from($lane::path_limit_hit(a[0].parse().unwrap())).to_string(),
            "turn-left" => $lane::turn_left(a[0].parse().unwrap()).to_string(),
            "over-limit" => u8::from($lane::over_limit(
                a[0].parse().unwrap(), a[1].parse().unwrap(), flag(a[2])
            )).to_string(),
            _ => panic!("unknown operation {}", $op),
        }
    }};
}

macro_rules! perf {
    ($lane:ident, $rounds:expr, $path:expr, $id:expr) => {{
        for cell in ["relative_path L", "safe_id_ok M", "uuid_ok tiny"] {
            let start = Instant::now();
            let mut checksum: usize = 0;
            for _ in 0..$rounds * 1000 {
                let value = match cell {
                    "relative_path L" => black_box($lane::relative_path("/work", black_box($path), false)).text_bytes().len(),
                    "safe_id_ok M" => usize::from(black_box($lane::safe_id_ok(black_box($id)))),
                    _ => usize::from(black_box($lane::uuid_ok(black_box("Abcd1234-00Fe-51a0-899a-112233445566")))),
                };
                checksum = checksum.wrapping_add(value);
            }
            println!("{} {cell} {:?} checksum={checksum}", stringify!($lane), start.elapsed());
        }
    }};
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] == "perf" {
        let rounds: usize = args[2].parse().unwrap();
        let path = "component//./".repeat(2048) + "leaf";
        let id = "Abc-0_.".repeat(64) + "x";
        perf!(hand, rounds, path.as_str(), id.as_str());
        #[cfg(not(hand_only))]
        perf!(sol, rounds, path.as_str(), id.as_str());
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
