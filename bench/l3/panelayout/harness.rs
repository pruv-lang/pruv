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

fn unhex(token: &str) -> String {
    let s = token.strip_prefix('s').unwrap();
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}
fn hex(s: &str) -> String {
    let mut out = String::from("s");
    for b in s.bytes() {
        write!(out, "{b:02x}").unwrap();
    }
    out
}
fn strings<'a>(tokens: &mut impl Iterator<Item = &'a str>) -> Vec<String> {
    let n: usize = tokens.next().unwrap().parse().unwrap();
    tokens.take(n).map(unhex).collect()
}

fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut tokens = line.split_ascii_whitespace();
        let tag = tokens.next().unwrap();
        let text = unhex(tokens.next().unwrap());
        let count = tokens.next().unwrap().parse().unwrap();
        let ids = strings(&mut tokens);
        let fresh = strings(&mut tokens);
        let lookup = strings(&mut tokens);
        assert!(tokens.next().is_none());
        let run = |trace| judge(black_box(&text), count, &ids, &fresh, &lookup, trace);
        if smoke {
            assert_ne!(tag, "-");
            for _ in 0..100 {
                black_box(run(false));
            }
            let start = Instant::now();
            for _ in 0..6000 {
                black_box(run(false));
            }
            println!("{}", start.elapsed().as_nanos());
        } else {
            println!("{}", hex(run(true).as_str()));
        }
    }
}
