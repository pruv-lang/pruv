#[cfg_attr(pruv, path = "@SOL@")]
#[cfg_attr(not(pruv), path = "@HAND@")]
mod implementation;
#[cfg(pruv)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(pruv))]
use implementation as hand;

use std::{hint::black_box, time::Instant};

fn text(token: &str) -> String {
    let hex = token.strip_prefix('s').unwrap();
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn flag(token: &str) -> bool {
    match token {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {token}"),
    }
}

fn num(token: &str) -> i64 {
    token.parse().unwrap()
}

fn case_result(line: &str) -> i64 {
    use implementation::*;
    let tokens: Vec<_> = line.split_ascii_whitespace().collect();
    match tokens.as_slice() {
        ["effect_code", code] => effect_code(num(code)),
        ["period_ms", has, seconds] => period_ms(flag(has), num(seconds)),
        ["same_spec", ak, bk, ahu, au, bhu, bu, ahp, ap, bhp, bp, ao, bo,
            ac, bc, at, bt, ad, bd, ahs, asec, bhs, bsec] => {
            same_spec(num(ak), num(bk), flag(ahu), &text(au), flag(bhu), &text(bu),
                flag(ahp), &text(ap), flag(bhp), &text(bp), flag(ao), flag(bo),
                &text(ac), &text(bc), num(at), num(bt), &text(ad), &text(bd),
                flag(ahs), num(asec), flag(bhs), num(bsec))
        }
        ["grid_after", next, period, now] => grid_after(num(next), num(period), num(now)),
        ["clamp_next", next, now, period] => clamp_next(num(next), num(now), num(period)),
        ["target_min", has, target, candidate] => target_min(flag(has), num(target), num(candidate)),
        ["missed_count", from, to, period] => missed_count(num(from), num(to), num(period)),
        ["stalled", now, next, period] => stalled(num(now), num(next), num(period)),
        ["wake_missed", has, now, seen, period] => wake_missed(flag(has), num(now), num(seen), num(period)),
        ["wake_covered", has_stall, stall_at, has_since, since, now] => {
            wake_covered(flag(has_stall), num(stall_at), flag(has_since), num(since), num(now))
        }
        _ => panic!("invalid case {line}"),
    }
}

const CELLS: [&str; 3] = ["grid_after M", "same_spec tiny", "missed_count M"];

fn measure<T>(
    cell: &str, implementation: &str, inputs: &[T], rounds: usize, evaluate: impl Fn(&T) -> i64,
) {
    assert!(rounds > 0);
    let mut times = Vec::with_capacity(rounds);
    let mut checksum = 0;
    for round in 0..rounds {
        let start = Instant::now();
        let actual = black_box(inputs).iter().map(&evaluate).fold(0_i64, i64::wrapping_add);
        let elapsed = start.elapsed().as_nanos() as f64;
        let actual = black_box(actual);
        if round == 0 {
            checksum = actual;
        }
        assert_eq!(checksum, actual);
        times.push(elapsed / inputs.len() as f64);
    }
    times.sort_by(f64::total_cmp);
    let median = (times[(rounds - 1) / 2] + times[rounds / 2]) / 2.0;
    println!("{cell} {implementation} {median:.6} {checksum}");
}

fn time_inputs() -> Vec<(i64, i64, i64)> {
    let mut seed = 0x15d7f777_u64;
    let mut random = |limit| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % limit) as i64
    };
    (0..1_000_000).map(|_| {
        (random(1_000_000_000_000_001), random(1_000_000_000_000_001), random(1_000_000_000_000) + 1)
    }).collect()
}

macro_rules! measure_cell {
    ($port:ident, $cell:expr, $implementation:expr, $rounds:expr) => {
        match $cell {
            "grid_after M" => measure($cell, $implementation, &time_inputs(), $rounds,
                |&(next, now, period)| $port::grid_after(next, period, now)),
            "missed_count M" => measure($cell, $implementation, &time_inputs(), $rounds,
                |&(from, to, period)| $port::missed_count(from, to, period)),
            "same_spec tiny" => {
                // LMAPJE-P1: one call per case through the wide entry.
                let inputs: Vec<_> = (0..64).map(|i| {
                    (i & 1 != 0, i & 2 != 0, i & 4 != 0,
                        ["", "home", "other", "💡"][(i >> 3) & 3],
                        if i & 32 != 0 { "run" } else { "stop" })
                }).collect();
                measure($cell, $implementation, &inputs, $rounds,
                    |&(has_url, on, has_seconds, cwd, command)| {
                        $port::same_spec(1, 1, has_url, "url", has_url, "url",
                            true, "", true, "", on, on, command, "run", 30, 30,
                            cwd, "home", has_seconds, 60, has_seconds, 60)
                    });
            }
            _ => panic!("invalid cell {}", $cell),
        }
    };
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
            for cell in CELLS {
                println!("{cell}");
            }
        }
        [_, mode, rounds, cell, port] if mode == "perf" => {
            let rounds = rounds.parse().unwrap();
            match port.as_str() {
                "hand" => measure_cell!(hand, cell.as_str(), port, rounds),
                #[cfg(pruv)]
                "pruv" => measure_cell!(implementation, cell.as_str(), port, rounds),
                _ => panic!("unavailable implementation {port}"),
            }
        }
        _ => panic!("expected cases <file>, cells, or perf <rounds> <cell> <impl>"),
    }
}
