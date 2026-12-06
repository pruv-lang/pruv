#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const MAX: usize = 4096;

fn decode(token: &str) -> Option<String> {
    match token {
        "-" => None,
        "~" => Some(String::new()),
        _ => {
            let bytes = (0..token.len()).step_by(2)
                .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect();
            Some(String::from_utf8(bytes).unwrap())
        }
    }
}

fn hex(value: Option<&str>) -> String {
    match value {
        None => "-".into(),
        Some("") => "~".into(),
        Some(s) => s.bytes().map(|b| format!("{b:02x}")).collect(),
    }
}

macro_rules! cases {
    ($lane:ident, $line:expr) => {{
        let fields: Vec<_> = $line.split_whitespace().collect();
        let flag = |i: usize| fields[i] == "1";
        let path_ok = |path: Option<&str>| path.is_some_and(|s| $lane::path_usable(s, MAX, flag(1)));
        match fields[0] {
            "U" => u8::from(path_ok(decode(fields[2]).as_deref())).to_string(),
            "L" => {
                let accept = $lane::load_accepts(flag(2), flag(3), flag(4), fields[5].parse().unwrap());
                let mut result = u8::from(accept).to_string();
                for token in &fields[6..] {
                    result.push('|');
                    let value = decode(token);
                    result.push_str(&hex(value.as_deref().filter(|s| accept && path_ok(Some(s)))));
                }
                result
            }
            "S" => {
                let value = decode(fields[2]);
                let before = decode(fields[3]);
                let verdict = $lane::set_verdict(value.is_none(), path_ok(value.as_deref()));
                let mut after = match verdict {
                    0 => value.as_deref(),
                    1 => None,
                    2 => before.as_deref(),
                    _ => panic!("invalid set verdict"),
                };
                let mut outcome = verdict;
                if verdict != 2 && flag(4) {
                    after = match $lane::rollback(before.is_some()) {
                        0 => before.as_deref(),
                        1 => None,
                        _ => panic!("invalid rollback verdict"),
                    };
                    outcome += 3;
                }
                format!("{outcome}|{}", hex(after))
            }
            "C" => {
                let message = decode(fields[1]);
                let code = decode(fields[2]);
                let cause = message.as_deref().and_then(|s| {
                    let end = $lane::cause_head_end(s);
                    if end == 0 { None } else { Some(&s[..end]) }
                }).or(code.as_deref()).unwrap_or("unknown error");
                hex(Some(cause))
            }
            _ => panic!("unknown case"),
        }
    }};
}

fn measure(name: &str, lane: &str, rounds: usize, calls: usize, mut batch: impl FnMut() -> usize) {
    black_box(batch());
    let mut times = Vec::with_capacity(rounds);
    let mut check = 0;
    let start_allocs = ALLOCS.load(Ordering::Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        check = black_box(batch());
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Ordering::Relaxed) - start_allocs;
    times.sort_unstable();
    let median = times[rounds / 2];
    let per_call = median as f64 / calls as f64;
    let allocs_per_round = allocs as f64 / rounds as f64;
    println!(
        "{{\"name\":\"{name}\",\"lane\":\"{lane}\",\"calls\":{calls},\"median_ns\":{median},\"per_call_ns\":{per_call},\"allocs_per_round\":{allocs_per_round},\"check\":{check}}}"
    );
}

macro_rules! measure_both {
    ($name:expr, $rounds:expr, $calls:expr, |$lane:ident| $batch:expr) => {
        measure($name, "hand", $rounds, $calls, { use crate::hand as $lane; $batch });
        measure($name, "pruv", $rounds, $calls, { use crate::sol as $lane; $batch });
    };
}

fn perf(rounds: usize, cell: &str) {
    let (units, calls) = match cell {
        "M" => (256, 4096),
        "L" => (4096, 512),
        _ => panic!("expected M or L"),
    };
    let paths = [
        format!("/{}x", "😀".repeat((units - 2) / 2)),
        format!("C:/{}", "é".repeat(units - 3)),
    ];
    measure_both!("path_usable", rounds, calls, |lane| || {
        (0..calls).map(|k| {
            usize::from(lane::path_usable(black_box(&paths[k % 2]), black_box(MAX), black_box(k % 2 != 0)))
        }).sum()
    });
    if cell == "L" {
        let messages: Vec<_> = (0..32)
            .map(|k| format!("E{k}: {}, discarded", "한😀".repeat(1024))).collect();
        measure_both!("cause_head_end", rounds, calls, |lane| || {
            (0..calls).map(|k| lane::cause_head_end(black_box(&messages[k % messages.len()]))).sum()
        });
    }
    if cell == "M" {
        measure_both!("set_verdict", rounds, calls, |lane| || {
            (0..calls).map(|k| lane::set_verdict(black_box(k % 3 == 0), black_box(k % 2 == 0)) as usize).sum()
        });
        measure_both!("load_accepts", rounds, calls, |lane| || {
            (0..calls).map(|k| usize::from(lane::load_accepts(
                black_box(k % 3 != 1), black_box(true), black_box(k % 5 != 0), black_box((k % 3) as i64),
            ))).sum()
        });
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                println!("{}\t{}", cases!(hand, line), cases!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases FILE | perf ROUNDS CELL"),
    }
}
