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
use std::{
    fmt::Write as _,
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};

fn encode(out: &mut String, s: &str) {
    out.push_str(" s");
    for b in s.bytes() {
        write!(out, "{b:02x}").unwrap();
    }
}

fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (_, hex) = line.split_once(' ').unwrap();
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let input = String::from_utf8(bytes).unwrap();
        if smoke {
            let start = Instant::now();
            for _ in 0..20 {
                black_box(sol::split_memory_text(black_box(&input)));
            }
            println!("{}", start.elapsed().as_nanos());
            continue;
        }
        let result = sol::split_memory_text(&input);
        let mut row = format!("{} {} {}", result.dropped, result.more, result.items.len());
        for item in &result.items {
            encode(&mut row, &item.text);
            if let Some(name) = &item.section {
                encode(&mut row, name)
            } else {
                row.push_str(" -")
            }
            write!(row, " {}", item.noise).unwrap();
        }
        println!("{row}");
    }
}
