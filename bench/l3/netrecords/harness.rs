#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn number(value: &str) -> i64 { value.parse().unwrap() }
fn flag(value: &str) -> bool { value == "1" }
fn bit(value: bool) -> i64 { value as i64 }
fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn ints(value: &str) -> Vec<i64> {
    if value == "-" { return Vec::new(); }
    value.split(',').map(|x| x.parse().unwrap()).collect()
}
fn csv(list: &[i64]) -> String {
    if list.is_empty() { return "-".to_string(); }
    list.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

macro_rules! confirm_out {
    ($m:ident, $w:expr) => {{
        let w: &Vec<&str> = $w;
        let (main, is_doc, eq) = (ints(w[2]), ints(w[3]), ints(w[4]));
        let mut lift = vec![9i64; main.len()];
        let count = $m::confirm_pick(flag(w[1]), &main, &is_doc, &eq, &mut lift);
        format!("{count};{}", csv(&lift))
    }};
}
macro_rules! verdict_out {
    ($m:ident, $w:expr) => {{
        let w: &Vec<&str> = $w;
        $m::net_event_verdict(number(w[1]), flag(w[2]), flag(w[3]), flag(w[4]), flag(w[5]), flag(w[6]), flag(w[7]), flag(w[8]), flag(w[9]), flag(w[10]))
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    match w[0] {
        "S" => { let s = string(w[1]); let m = number(w[2]); format!("{}|{}", hand::slice_end(&s, m), sol::slice_end(&s, m)) }
        "P" => { let s = string(w[1]); format!("{}|{}", bit(hand::post_cut(&s)), bit(sol::post_cut(&s))) }
        "H" => { let (a, b) = (string(w[1]), string(w[2])); format!("{}|{}", hand::header_cost(&a, &b), sol::header_cost(&a, &b)) }
        "W" => {
            let v: Vec<i64> = w[1..7].iter().map(|x| number(x)).collect();
            format!("{}|{}", hand::net_weight(v[0], v[1], v[2], v[3], v[4], v[5]), sol::net_weight(v[0], v[1], v[2], v[3], v[4], v[5]))
        }
        "B" => { let (a, b, c) = (number(w[1]), number(w[2]), number(w[3])); format!("{}|{}", hand::bytes_after(a, b, c), sol::bytes_after(a, b, c)) }
        "R" => { let weights = ints(w[1]); let b = number(w[2]); format!("{}|{}", hand::ring_evict(&weights, b), sol::ring_evict(&weights, b)) }
        "C" => format!("{}|{}", confirm_out!(hand, &w), confirm_out!(sol, &w)),
        "M" => format!("{}|{}", bit(hand::is_main(flag(w[1]), flag(w[2]))), bit(sol::is_main(flag(w[1]), flag(w[2])))),
        "V" => format!("{}|{}", verdict_out!(hand, &w), verdict_out!(sol, &w)),
        "E" => format!("{}|{}", hand::edit_candidate(number(w[1]), flag(w[2])), sol::edit_candidate(number(w[1]), flag(w[2]))),
        "X" => { let (k, v) = (ints(w[1]), ints(w[2])); format!("{}|{}", hand::edit_scan(&k, &v), sol::edit_scan(&k, &v)) }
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
    // L: a 201-entry ring whose weights sum just past 1 MiB, many calls (a few oldest records drop);
    // M: net_weight over 100k scalar rows and confirm_pick over 200 records;
    // slice_end_L: 1 MiB of mixed text cut at 2048 / 1000 / 100 units; tiny: the edit_candidate loop (LMAPJE-P1 shape, smoke only).
    let ring: Vec<i64> = (0..201).map(|i| 5200 + (i * 7) % 90).collect();
    let bytes: i64 = ring.iter().sum::<i64>();
    let main: Vec<i64> = (0..200).map(|i| (i % 3 != 0) as i64).collect();
    let is_doc: Vec<i64> = (0..200).map(|i| (i % 5 != 0) as i64).collect();
    let eq: Vec<i64> = (0..200).map(|i| (i % 7 != 0) as i64).collect();
    let texts: Vec<String> = (0..64).map(|i| match i % 4 {
        0 => "GET /api/v1/items?id=42&q=caf\u{e9} ".repeat(120),
        1 => "https://example.com/\u{4e2d}\u{6587}/path?x=1".repeat(100),
        2 => "Accept: text/html,application/xhtml+xml ".repeat(90),
        _ => "\u{1f600}ok ".repeat(900),
    }).collect();
    macro_rules! lanes {
        ($m:ident) => {
            measure(concat!("ring_evict_L_", stringify!($m)), rounds, 200_000, || {
                $m::ring_evict(black_box(&ring), black_box(bytes))
            });
            measure(concat!("ring_evict_deep_L_", stringify!($m)), rounds, 100_000, || {
                $m::ring_evict(black_box(&ring), black_box(bytes * 2))
            });
            measure(concat!("net_weight_M_", stringify!($m)), rounds, 20, || {
                let mut sum = 0i64;
                for i in 0..100_000i64 {
                    sum += $m::net_weight(black_box(i % 2048), black_box(i % 97), black_box(i % 5), black_box(i % 31), black_box(i % 700), black_box(i % 400));
                }
                sum
            });
            measure(concat!("confirm_pick_M_", stringify!($m)), rounds, 50_000, || {
                let mut lift = vec![0i64; 200];
                $m::confirm_pick(black_box(true), black_box(&main), black_box(&is_doc), black_box(&eq), &mut lift) + lift[3]
            });
            measure(concat!("slice_end_L_", stringify!($m)), rounds, 10, || {
                let mut sum = 0i64;
                for t in &texts { sum += $m::slice_end(black_box(t), 2048) + $m::slice_end(black_box(t), 1000) + $m::slice_end(black_box(t), 100); }
                sum
            });
            measure(concat!("edit_candidate_tiny_", stringify!($m)), rounds, 2_000_000, || {
                $m::edit_candidate(black_box(1), black_box(true)) + $m::edit_candidate(black_box(2), black_box(false))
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
