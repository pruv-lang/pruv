#![allow(dead_code, unused_variables, unused_parens)]

#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod solution;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn bytes(hex: &str) -> Vec<u8> {
    if hex == "-" { return Vec::new(); }
    assert_eq!(hex.len() % 2, 0);
    (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

fn numbers(values: impl IntoIterator<Item = i64>) -> String {
    let mut out = String::new();
    for value in values {
        if !out.is_empty() { out.push(','); }
        write!(out, "{value}").unwrap();
    }
    if out.is_empty() { out.push('-'); }
    out
}

fn column(values: impl IntoIterator<Item = i64>) -> Vec<i64> {
    values.into_iter().collect()
}

// Rows in order, all columns of one row together.
fn table<const N: usize>(columns: [Vec<i64>; N]) -> String {
    let columns = &columns;
    numbers((0..columns[0].len()).flat_map(|i| columns.iter().map(move |c| c[i])))
}

macro_rules! common {
    ($port:ident, $op:expr, $bytes:expr, $arg:expr) => {{
        use $port as p;
        match $op {
            "change-list" => p::change_list().to_string(),
            "ref" => i64::from(p::ref_part_keeps(std::str::from_utf8($bytes).unwrap())).to_string(),
            "names" => numbers(p::names($bytes).as_slice().iter().copied()),
            "status" => {
                let row = p::status_pairs($bytes, $arg);
                format!("{}:{}", i64::from(row.overflow), numbers(row.spans))
            }
            "numstat" => {
                let r = p::numstat(std::str::from_utf8($bytes).unwrap());
                table([column(r.added), column(r.removed), column(r.path_start), column(r.path_end)])
            }
            "tree" => {
                let r = p::tree(std::str::from_utf8($bytes).unwrap(), $arg == 1);
                table([column(r.kind), column(r.oid_start), column(r.oid_end), column(r.size),
                    column(r.path_start), column(r.path_end)])
            }
            _ => unreachable!(),
        }
    }};
}

fn perf_input(cell: &str, n: usize) -> String {
    let mut text = String::new();
    for i in 0..n {
        let path = i % (n / 2).max(1);
        match cell {
            "names-L" => write!(text, "작업/{path}\0").unwrap(),
            "status_pairs-M" | "status_pairs-L" => write!(text, "M\0작업/{path}\0").unwrap(),
            "numstat-M" => write!(text, "12\t3\t작업/{i}\0").unwrap(),
            "tree-M" | "tree-L" => write!(text,
                "100644 blob 0123456789abcdef0123456789abcdef01234567      12\t작업/{i}\0").unwrap(),
            _ => unreachable!(),
        }
    }
    text
}

macro_rules! bench {
    ($port:ident, $cell:expr, $text:expr) => {{
        use $port as p;
        match $cell {
            "names-L" => { black_box(p::names($text.as_bytes())); }
            "status_pairs-M" | "status_pairs-L" => { black_box(p::status_pairs($text.as_bytes(), 1 << 40)); }
            "numstat-M" => { black_box(p::numstat($text)); }
            "tree-M" | "tree-L" => { black_box(p::tree($text, true)); }
            _ => unreachable!(),
        }
    }};
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        let cell = args[3].as_str();
        let n: usize = args[4].parse().unwrap();
        let text = perf_input(cell, n);
        let loops = (250_000 / n).clamp(3, 2_000);
        let start = Instant::now();
        for _ in 0..loops {
            let input = black_box(text.as_str());
            if args[2] == "hand" { bench!(hand, cell, input); }
            else { bench!(solution, cell, input); }
        }
        println!("{}", start.elapsed().as_secs_f64() * 1e9 / loops as f64);
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let op = words.next().unwrap();
        let bytes = bytes(words.next().unwrap_or("-"));
        let arg = words.next().map_or(0, |word| word.parse().unwrap());
        assert!(words.next().is_none());
        println!("{}|{}", common!(hand, op, &bytes, arg), common!(solution, op, &bytes, arg));
    }
}
