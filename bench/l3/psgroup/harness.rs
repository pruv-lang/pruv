#[cfg_attr(pruv, path = "@SOL@")]
#[cfg_attr(not(pruv), path = "@HAND@")]
mod implementation;
#[cfg(pruv)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(pruv))]
use implementation as hand;

use std::{hint::black_box, time::Instant};

const CELLS: [&str; 3] = ["members_state L", "members_state M", "ps_exit_state tiny"];

fn text(token: &str) -> String {
    let hex = token.strip_prefix('s').unwrap();
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn case_result(line: &str) -> i64 {
    let tokens: Vec<_> = line.split_ascii_whitespace().collect();
    match tokens.as_slice() {
        ["members_state", stdout, pgid, own, observe] => implementation::members_state(
            &text(stdout), pgid.parse().unwrap(), own.parse().unwrap(), observe.parse().unwrap(),
        ),
        ["ps_exit_state", has_pid, code] => {
            assert!(matches!(*has_pid, "0" | "1"));
            implementation::ps_exit_state(*has_pid == "1", code.parse().unwrap())
        }
        _ => panic!("invalid case"),
    }
}

fn measure(rounds: usize, calls: usize, mut evaluate: impl FnMut(usize) -> i64) -> (f64, i64) {
    assert!(rounds > 0);
    let mut timings = Vec::with_capacity(rounds);
    let mut checksum = 0;
    for _ in 0..rounds {
        let start = Instant::now();
        let sum: i64 = (0..calls).map(|i| black_box(evaluate(black_box(i)))).sum();
        timings.push(start.elapsed().as_nanos() as f64 / calls as f64);
        checksum += sum;
    }
    timings.sort_by(f64::total_cmp);
    ((timings[(rounds - 1) / 2] + timings[rounds / 2]) / 2.0, checksum)
}

fn ps_table(rows: usize) -> String {
    use std::fmt::Write;
    let mut stdout = String::with_capacity(9 + rows * 16);
    stdout.push_str("PID PGID\n");
    for i in 0..rows - 1 {
        writeln!(stdout, "{} 1234567", 1000000 + i).unwrap();
    }
    stdout.push_str("7654321 7654321\n");
    stdout
}

fn perf(rounds: usize, cell: &str, imp: &str) {
    let (time, checksum) = match cell {
        "members_state L" | "members_state M" => {
            let (rows, calls) = if cell == "members_state L" { (200_000, 12) } else { (2_000, 512) };
            let stdout = ps_table(rows);
            match imp {
                "hand" => measure(rounds, calls, |_| hand::members_state(black_box(&stdout), 7654321, 1, 2)),
                #[cfg(pruv)]
                "pruv" => measure(rounds, calls, |_| implementation::members_state(black_box(&stdout), 7654321, 1, 2)),
                _ => panic!("unknown implementation {imp}"),
            }
        }
        "ps_exit_state tiny" => {
            let inputs: Vec<_> = (0..262_144).map(|i| (i % 3 != 0, i % 5 - 2)).collect();
            match imp {
                "hand" => measure(rounds, inputs.len(), |i| hand::ps_exit_state(inputs[i].0, inputs[i].1)),
                #[cfg(pruv)]
                "pruv" => measure(rounds, inputs.len(), |i| implementation::ps_exit_state(inputs[i].0, inputs[i].1)),
                _ => panic!("unknown implementation {imp}"),
            }
        }
        _ => panic!("unknown cell {cell}"),
    };
    println!("{cell} {imp} {time:.3} {checksum}");
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_, mode, file] if mode == "cases" => {
            for line in std::fs::read_to_string(file).unwrap().lines() {
                println!("{}", case_result(line));
            }
        }
        [_, mode] if mode == "cells" => {
            for cell in CELLS { println!("{cell}"); }
        }
        [_, mode, rounds, cell, imp] if mode == "perf" => {
            perf(rounds.parse().unwrap(), cell, imp);
        }
        _ => panic!("expected cases <file>, cells, or perf <rounds> <cell> <impl>"),
    }
}
