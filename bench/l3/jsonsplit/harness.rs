#![allow(dead_code)]
#[cfg(not(hand_only))]
#[path = "@SOL@"] mod sol;
#[path = "hand/jsonsplit.rs"] mod hand;

use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;

// LMAPGM-G2: LLVM uses the plain result record for new_split and
// end_of_input, and pruv_elements::Split for feed's inout record.
macro_rules! copy_split {
    ($ty:path, $s:expr) => {{
        let s = &$s;
        $ty {
            phase: s.phase, first: s.first, opened: s.opened, started: s.started,
            after_comma: s.after_comma, depth: s.depth, in_string: s.in_string,
            escape: s.escape, overflow: s.overflow, size: s.size,
        }
    }};
}

macro_rules! fields {
    ($s:expr) => {{
        let s = &$s;
        [s.phase, s.first as i64, s.opened as i64, s.started as i64,
         s.after_comma as i64, s.depth, s.in_string as i64, s.escape as i64,
         s.overflow as i64, s.size]
    }};
}

#[cfg(not(hand_only))]
type SolSplit = @SOL_SPLIT@;

#[cfg(not(hand_only))]
fn sol_new() -> SolSplit {
    @SOL_NEW@
}

#[cfg(not(hand_only))]
fn sol_end(s: SolSplit) -> i64 {
    @SOL_END@
}

fn unhex(word: &str) -> Vec<u8> {
    if word == "-" {
        return Vec::new();
    }
    (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect()
}

macro_rules! cases {
    ($payload:expr, $new:path, $feed:path, $end:path, $limit:path) => {
        for line in $payload.lines() {
            let mut words = line.split_ascii_whitespace();
            let max = words.next().unwrap().parse::<i64>().unwrap();
            let mut state = $new();
            let mut steps = String::new();
            let initial = fields!(state);
            for (index, word) in words.enumerate() {
                let chunk = unhex(word);
                let events = $feed(&mut state, &chunk, max);
                if index != 0 {
                    steps.push(',');
                }
                write!(&mut steps, "[{:?},{:?}]", fields!(state), events.as_slice()).unwrap();
            }
            println!("[{},{},{initial:?},[{steps}]]", $limit(), $end(state));
        }
    };
}

fn smoke(rounds: usize) {
    const N: usize = 1 << 20;
    let mut many = vec![b'0'; N];
    many[0] = b'[';
    many[N - 2] = b' ';
    many[N - 1] = b']';
    for i in (2..N - 2).step_by(2) {
        many[i] = b',';
    }
    let mut long = vec![b'x'; N];
    long[0] = b'[';
    long[1] = b'"';
    long[N - 2] = b'"';
    long[N - 1] = b']';
    for (cell, input, width) in [("M", &many, N), ("L", &long, N), ("X", &long, 64)] {
        macro_rules! lane {
            ($name:literal, $new:path, $feed:path, $limit:path) => {{
                let mut times = Vec::with_capacity(rounds);
                let limit = $limit();
                for _ in 0..rounds {
                    let mut state = $new();
                    let start = Instant::now();
                    for chunk in input.chunks(width) {
                        black_box($feed(&mut state, black_box(chunk), limit));
                    }
                    times.push(start.elapsed().as_nanos());
                }
                times.sort_unstable();
                println!("smoke {cell} {} median_ns={}", $name, times[rounds / 2]);
            }};
        }
        lane!("hand", hand::new_split, hand::feed, hand::json_element_limit);
        #[cfg(not(hand_only))]
        lane!("pruv", sol_new, sol::feed, sol::json_element_limit);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" => {
            let payload = std::fs::read_to_string(&args[2]).unwrap();
            cases!(payload, hand::new_split, hand::feed, hand::end_of_input, hand::json_element_limit);
        }
        #[cfg(not(hand_only))]
        "pruv" => {
            let payload = std::fs::read_to_string(&args[2]).unwrap();
            cases!(payload, sol_new, sol::feed, sol_end, sol::json_element_limit);
        }
        "perf" => smoke(args[2].parse().unwrap()),
        _ => panic!("usage: hand|pruv <cases.txt> or perf <rounds>"),
    }
}
