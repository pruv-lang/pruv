#[path = "hand/copypreview.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn unhex(word: &str) -> String {
    String::from_utf8((0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn names(word: &str) -> Vec<String> {
    if word.is_empty() { return Vec::new(); }
    word.split(',').map(|value| unhex(value.strip_prefix('@').unwrap())).collect()
}

fn ints(word: &str) -> Vec<i64> {
    if word.is_empty() { return Vec::new(); }
    word.split(',').map(|value| value.parse().unwrap()).collect()
}

fn csv(items: impl IntoIterator<Item = i64>) -> String {
    items.into_iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

macro_rules! case {
    ($lane:ident, $input:expr) => {{
        let words: Vec<_> = $input.split('\t').collect();
        let flag = |i: usize| words[i] == "1";
        let int = |i: usize| words[i].parse::<i64>().unwrap();
        let text = |i: usize| unhex(words[i]);
        let array = |i: usize| ints(words[i]);
        match words[0] {
            "manifest" => {
                let rows = $lane::manifest_new(&array(1), &array(2));
                let result = $lane::manifest_counts(&rows);
                csv([result.included, result.bytes, result.excluded])
            }
            "parent" => $lane::parent_code(&text(1), &array(2)).to_string(),
            "original" => $lane::original_code(int(1), flag(2), int(3), flag(4)).to_string(),
            "prefix" => $lane::excluded_above(&text(1), &text(2), &array(3), &array(4)).to_string(),
            "apply" => $lane::apply_code(flag(1), flag(2), int(3), flag(4), flag(5), flag(6), flag(7)).to_string(),
            "actions" => {
                let result = $lane::apply_counts(&array(1));
                csv([result.write, result.conflicts])
            }
            "skip" => i64::from($lane::in_skip_dir(&text(1))).to_string(),
            "clean" => $lane::clean_code(int(1), flag(2), flag(3), flag(4), flag(5)).to_string(),
            "lose" => i64::from($lane::lose_name(int(1))).to_string(),
            "deleted" => csv($lane::deleted_list(&names(words[1]), &array(2), &names(words[3]))
                             .as_slice().iter().copied()),
            entry => panic!("unknown entry {entry}"),
        }
    }};
}

fn measure(iterations: usize, mut run: impl FnMut(usize) -> i64) {
    let mut checksum = 0i64;
    let start = Instant::now();
    for i in 0..iterations {
        checksum = checksum.wrapping_add(black_box(run(i)));
    }
    println!("{} {checksum}", start.elapsed().as_nanos() as f64 / iterations as f64);
}

macro_rules! time_lane {
    ($lane:ident, $cell:expr, $iterations:expr) => {{
        match $cell {
            "excluded_above-L" => {
                let mut path = vec!["깊이"; 96].join("/");
                let mut text = String::new();
                let mut ends = Vec::new();
                let mut include = vec![1; 4096];
                for i in 0..4095 {
                    text.push_str(&format!("dir/item-{i}"));
                    ends.push(text.len() as i64);
                }
                text.push_str(&path);
                ends.push(text.len() as i64);
                include[4095] = 0;
                path.push_str("/leaf");
                measure($iterations, |_| $lane::excluded_above(black_box(&path), black_box(&text),
                    black_box(&ends), black_box(&include)));
            }
            "apply_code-M" => {
                let inputs: Vec<_> = (0..256).map(|n| (0..7).map(|bit| n & (1 << bit) != 0)
                    .collect::<Vec<_>>()).collect();
                measure($iterations, |i| {
                    let f = black_box(&inputs[i % inputs.len()]);
                    $lane::apply_code(f[0], f[1], (i % 3) as i64, f[3], f[4], f[5], f[6])
                });
            }
            "manifest_counts-L" => {
                let include: Vec<_> = (0..16384).map(|i| i64::from(i % 3 != 0)).collect();
                let sizes: Vec<i64> = (0..16384).map(|i| i + 1).collect();
                let rows = $lane::manifest_new(&include, &sizes);
                measure($iterations, |_| {
                    let result = $lane::manifest_counts(black_box(&rows));
                    result.included + result.bytes + result.excluded
                });
            }
            "manifest_new-L" => {
                let include: Vec<_> = (0..16384).map(|i| i64::from(i % 3 != 0)).collect();
                let sizes: Vec<i64> = (0..16384).map(|i| i + 1).collect();
                measure($iterations, |_| {
                    let rows = $lane::manifest_new(black_box(&include), black_box(&sizes));
                    black_box(&rows);
                    1
                });
            }
            cell => panic!("unknown cell {cell}"),
        }
    }};
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let is_hand = args[1] == "hand";
    if let Some(cell) = args.get(2) {
        let iterations = args[3].parse().unwrap();
        if is_hand {
            time_lane!(hand, cell.as_str(), iterations);
        } else {
            #[cfg(not(hand_only))]
            time_lane!(solution, cell.as_str(), iterations);
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        if is_hand {
            println!("{}", case!(hand, &line));
        } else {
            #[cfg(not(hand_only))]
            println!("{}", case!(solution, &line));
        }
    }
}
