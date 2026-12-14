#![allow(dead_code, unused_imports, non_camel_case_types, non_snake_case)]
#[cfg(hand)]
#[path = "hand.rs"]
mod sol;
#[cfg(generated)]
#[path = "work/generated.rs"]
mod sol;
#[cfg(native)]
#[path = "work/native.rs"]
mod sol;
use sol::*;
use std::{
    fmt::Write as _,
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};

fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_ascii_whitespace();
        let tag = fields.next().unwrap();
        let s = fields.next().unwrap().parse().unwrap();
        let c = fields.next().unwrap().parse().unwrap();
        let hex = fields.next().unwrap().strip_prefix('s').unwrap();
        assert!(fields.next().is_none() && hex.len() % 2 == 0);
        let text = String::from_utf8(
            (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect(),
        )
        .unwrap();
        if smoke {
            macro_rules! time {
                ($n:expr, $call:expr) => {{
                    let start = Instant::now();
                    for _ in 0..$n {
                        black_box($call);
                    }
                    println!("{}", start.elapsed().as_nanos());
                }};
            }
            match tag {
                "key" => {
                    time!(30000, parse_cite_key(black_box(&text)));
                    time!(30000, cite_key(black_box(CiteRef { s, c })));
                }
                "text" => {
                    time!(200, excluded_ranges(black_box(&text)));
                    time!(200, find_citations(black_box(&text)));
                    time!(200, unique_citations(black_box(&text)));
                }
                _ => panic!(),
            }
            continue;
        }
        let mut out =
            parse_cite_key(&text).map_or_else(|| "-".to_owned(), |r| format!("{},{}", r.s, r.c));
        let key = cite_key(CiteRef { s, c });
        let ranges = excluded_ranges(&text);
        write!(out, " {} {}", key.as_str(), ranges.len()).unwrap();
        for span in &ranges {
            write!(out, " {} {}", span.start, span.end).unwrap();
        }
        let hits = find_citations(&text);
        write!(out, " {}", hits.len()).unwrap();
        for hit in &hits {
            write!(out, " {} {} {} {}", hit.s, hit.c, hit.start, hit.end).unwrap();
        }
        let refs = unique_citations(&text);
        write!(out, " {}", refs.len()).unwrap();
        for r in &refs {
            write!(out, " {} {}", r.s, r.c).unwrap();
        }
        println!("{out}");
    }
}
