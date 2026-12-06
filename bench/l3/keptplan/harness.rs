#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn number(value: &str) -> i64 { value.parse().unwrap() }
fn flag(value: &str) -> bool { value == "1" }

// Host glue composed in the order the TypeScript runs its IO: pre -> (probe) -> need_read -> (read) -> verdict.
macro_rules! item {
    ($m:ident, $w:expr) => {{
        let w: &Vec<&str> = $w;
        let (has_before, before_kind, safe) = (flag(w[1]), number(w[2]), flag(w[3]));
        let (state_kind, eq_before, readable) = (number(w[4]), flag(w[5]), flag(w[6]));
        let (has_after, after_kind, eq_after, shared, mixed) = (flag(w[7]), number(w[8]), flag(w[9]), flag(w[10]), flag(w[11]));
        let pre = $m::kept_item_pre(has_before, before_kind, safe);
        if pre != 0 {
            format!("{},0,105", pre)
        } else {
            let need = $m::kept_need_read(before_kind, state_kind, eq_before);
            let code = $m::kept_item_verdict(before_kind, state_kind, eq_before, readable, has_after, after_kind, eq_after, shared, mixed);
            format!("0,{},{}", need, code)
        }
    }};
}
macro_rules! write {
    ($m:ident, $w:expr) => {{
        let w: &Vec<&str> = $w;
        let gate = $m::kept_write_gate(flag(w[1]), number(w[2]), number(w[3]), flag(w[4]), number(w[5]), number(w[6]));
        if gate == 9 { $m::kept_write_end(flag(w[7]), flag(w[8])) } else { gate }
    }};
}
macro_rules! turns {
    ($m:ident, $w:expr) => {{
        let w: &Vec<&str> = $w;
        let (mut shared, mut mixed) = (false, false);
        let mut out = String::new();
        for slot in w[1].split(';') {
            let f: Vec<&str> = slot.split(',').collect();
            let step = $m::kept_turn_step(flag(f[0]), flag(f[1]), flag(f[2]), flag(f[3]), flag(f[4]), flag(f[5]), shared, mixed);
            if step < 0 { out = step.to_string(); break; }
            shared = step & 1 != 0;
            mixed = step & 2 != 0;
            out = step.to_string();
        }
        // the plan shows only the winning reason (shared before mixed), so project the flags the same way
        match out.parse::<i64>().unwrap() { 3 => "1".to_string(), _ => out }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    match w[0] {
        "I" => format!("{}|{}", item!(hand, &w), item!(sol, &w)),
        "W" => format!("{}|{}", write!(hand, &w), write!(sol, &w)),
        "E" => format!("{}|{}",
            hand::kept_trash_expect(number(w[1]), flag(w[2]), number(w[3]), flag(w[4])),
            sol::kept_trash_expect(number(w[1]), flag(w[2]), number(w[3]), flag(w[4]))),
        "S" => format!("{}|{}",
            hand::kept_same(number(w[1]), flag(w[2]), number(w[3]), flag(w[4])),
            sol::kept_same(number(w[1]), flag(w[2]), number(w[3]), flag(w[4]))),
        "T" => format!("{}|{}", turns!(hand, &w), turns!(sol, &w)),
        _ => panic!("unknown case {}", w[0]),
    }
}

fn measure(name: &str, rounds: usize, calls: usize, call: impl Fn() -> i64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut sum = 0;
    black_box(call());
    for _ in 0..rounds {
        let start = Instant::now();
        sum = 0;
        for _ in 0..calls { sum += black_box(call()); }
        samples.push(start.elapsed().as_nanos());
    }
    samples.sort_unstable();
    let median = samples[rounds / 2];
    println!("{{\"lane\":\"{name}\",\"calls\":{calls},\"median_ns\":{median},\"check\":{sum}}}");
}

fn perf(rounds: usize) {
    // M: 100k generated path states folded into one code sum (xorshift, fixed seed).
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    let mut states = Vec::with_capacity(100_000);
    for _ in 0..100_000 {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        let v = x as usize;
        states.push((v % 5, (v >> 3) % 5, (v >> 6) & 1 == 1, (v >> 7) & 1 == 1, (v >> 8) & 1 == 1,
            (v >> 9) % 5, (v >> 12) & 1 == 1, (v >> 13) % 7 == 0, (v >> 14) % 9 == 0));
    }
    macro_rules! lanes {
        ($module:ident) => {
            measure(concat!("item_verdict_tiny_", stringify!($module)), rounds, 2_000_000, || $module::kept_item_verdict(black_box(1), black_box(3), false, true, true, 1, true, false, false));
            measure(concat!("write_gate_tiny_", stringify!($module)), rounds, 2_000_000, || $module::kept_write_gate(black_box(true), black_box(1), 1, true, 2, 1));
            measure(concat!("item_verdict_M_", stringify!($module)), rounds, 20, || {
                let mut sum = 0i64;
                for s in black_box(&states) {
                    sum += $module::kept_item_verdict(s.0 as i64, s.1 as i64, s.2, s.3, s.4, s.5 as i64, s.6, s.7, s.8);
                }
                sum
            });
        };
    }
    lanes!(hand);
    lanes!(sol);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                println!("{}", case(&line.unwrap()));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases | perf <rounds>"),
    }
}
