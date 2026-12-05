#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn decode(token: &str) -> String {
    let bytes = if token == "-" {
        Vec::new()
    } else {
        (0..token.len()).step_by(2)
            .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect()
    };
    String::from_utf8(bytes).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    let mut result = String::new();
    for byte in bytes {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}

fn ints(token: &str) -> Vec<i64> {
    if token == "-" { return Vec::new(); }
    token.split(',').map(|part| part.parse().unwrap()).collect()
}

fn encode_ints(values: &[i64]) -> String {
    if values.is_empty() { return "-".into(); }
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! lane {
    ($module:ident, $case:ident, $bench:ident, $str_bytes:ident) => {
        fn $case(line: &str) -> String {
            let mut input = line.split_whitespace();
            let op = input.next().unwrap();
            let text = decode(input.next().unwrap());
            match op {
                "ref_at" => $module::ref_at(&text, input.next().unwrap().parse().unwrap()).to_string(),
                "ref_open" => $module::ref_open(&text, input.next().unwrap().parse().unwrap()).to_string(),
                "has_open" => u8::from($module::has_open(&text)).to_string(),
                "ref_candidates" => encode_ints($module::ref_candidates(&text).as_slice()),
                "split_pieces" => {
                    let candidates = ints(input.next().unwrap());
                    let flags = ints(input.next().unwrap());
                    encode_ints($module::split_pieces(&text, &candidates, &flags).as_slice())
                }
                "unescape_title" => hex($module::unescape_title(&text).$str_bytes()),
                "chat_ref_text" => hex($module::chat_ref_text(&text, &decode(input.next().unwrap())).$str_bytes()),
                "chat_ref_plain" => hex($module::chat_ref_plain(&text, &ints(input.next().unwrap())).$str_bytes()),
                _ => panic!("unknown operation {op}"),
            }
        }

        fn $bench(cell: &str) -> f64 {
            let id = "01234567-89ab-cdef-0123-456789abcdef";
            let unit = format!("한 @[제목😀](chat:{id}) ");
            let rounds;
            let start;
            match cell {
                "ref_candidates-L" => {
                    let mut text = unit.repeat(65536 / unit.len());
                    text.push_str(&"x".repeat(65536 - text.len()));
                    rounds = 100;
                    start = Instant::now();
                    for _ in 0..rounds {
                        black_box($module::ref_candidates(black_box(&text)));
                    }
                }
                "chat_ref_text-M" => {
                    let title = "한😀 〔\\[ \u{3000}\r\n\u{a0} ]".repeat(16);
                    rounds = 2000;
                    start = Instant::now();
                    for _ in 0..rounds {
                        black_box($module::chat_ref_text(black_box(&title), black_box(id)));
                    }
                }
                "chat_ref_plain-M" => {
                    let text = format!("{} @[서버](mcp:Abc-1234)", unit.repeat(12));
                    let accept = [1; 12];
                    rounds = 1000;
                    start = Instant::now();
                    for _ in 0..rounds {
                        black_box($module::chat_ref_plain(black_box(&text), black_box(&accept)));
                    }
                }
                _ => panic!("unknown bench cell {cell}"),
            }
            start.elapsed().as_nanos() as f64 / f64::from(rounds)
        }
    };
}

lane!(hand, hand_case, hand_bench, as_bytes);
#[cfg(not(llvm))]
lane!(sol, sol_case, sol_bench, as_bytes);
#[cfg(llvm)]
lane!(sol, sol_case, sol_bench, as_slice);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.len() > 1 {
        let bench = match args[2].as_str() {
            "hand" => hand_bench,
            "pruv" => sol_bench,
            lane => panic!("unknown lane {lane}"),
        };
        println!("{}", bench(&args[3]));
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", hand_case(&line), sol_case(&line));
    }
}
