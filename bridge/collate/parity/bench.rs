#[cfg(not(hand))]
mod implementation;

#[cfg(hand)]
mod implementation {
    pub fn pair(a: &str, b: &str, numeric: bool, base: bool) -> i64 {
        match (numeric, base) {
            (false, false) => pruv_collate::root(a, b),
            (true, false) => pruv_collate::root_numeric(a, b),
            (false, true) => pruv_collate::root_base(a, b),
            (true, true) => pruv_collate::root_numeric_base(a, b),
        }
    }

    pub fn ordered(mut items: Vec<String>, numeric: bool, base: bool) -> Vec<String> {
        items.sort_by(|a, b| pair(a, b, numeric, base).cmp(&0));
        items
    }
}

use implementation::{ordered, pair};
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let input = std::fs::read_to_string(args.next().unwrap()).unwrap();
    let values: Vec<String> = input.lines().map(String::from).collect();
    let mode: u8 = args.next().unwrap().parse().unwrap();
    let (numeric, base) = (mode & 1 != 0, mode & 2 != 0);
    let repeats = 200_000 / values.len();
    let mut sort_ns = 0;
    let mut compare_ns = 0;
    let mut checksum = 0;
    for pass in 0..=repeats {
        let copy = values.clone();
        let start = Instant::now();
        let sorted = black_box(ordered(copy, numeric, base));
        let elapsed = start.elapsed().as_nanos();
        if pass == 0 {
            std::fs::write(args.next().unwrap(), sorted.join("\n")).unwrap();
        } else {
            sort_ns += elapsed;
        }
        let start = Instant::now();
        let mut sum = 0;
        for w in values.windows(2) {
            sum += pair(&w[0], &w[1], numeric, base);
        }
        let elapsed = start.elapsed().as_nanos();
        if pass != 0 {
            compare_ns += elapsed;
            checksum += black_box(sum);
        }
    }
    println!("{} {} {}", sort_ns, compare_ns, checksum);
}
