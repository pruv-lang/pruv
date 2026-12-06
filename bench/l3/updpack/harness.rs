#![allow(dead_code)]
#[cfg(not(hand_only))]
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

fn decode(token: &str) -> String {
    if token == "~" {
        return String::new();
    }
    let bytes = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! cases {
    ($lane:ident, $line:expr) => {{
        let fields: Vec<_> = $line.split_whitespace().collect();
        let text = |i: usize| decode(fields[i]);
        let num = |i: usize| fields[i].parse::<i64>().unwrap();
        match fields[0] {
            "A" => $lane::archive_ext_code(&text(1)),
            "R" => i64::from($lane::range_ok(&text(1), num(2), num(3))),
            "P" => $lane::part_action(&text(1), &text(2)),
            "D" => i64::from($lane::part_reset(num(1), num(2))),
            "S" => $lane::space_verdict(num(1), num(2), num(3)),
            "L" => i64::from($lane::linux_job(&text(1))),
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

#[cfg(not(hand_only))]
fn perf(rounds: usize, cell: &str) {
    let name_calls = match cell {
        "M" => 100_000,
        "L" => 1_000_000,
        _ => panic!("expected M or L"),
    };
    let short_sha = "0123456789abcdef".repeat(4);
    let long_sha = "0123456789abcdef".repeat(12) + "xyz";
    let names: Vec<_> = (0..name_calls).map(|k| {
        let long = cell == "L" && k % 8 == 0;
        let sha = if long { &long_sha } else { &short_sha };
        let name = match (k / 8) % 4 {
            0 => format!("{sha}.part"),
            1 => format!("x{}.part", &sha[1..]),
            2 => format!("{sha}.zip"),
            _ => format!("other-{k}.part"),
        };
        (name, long)
    }).collect();
    measure_both!("part_action", rounds, name_calls, |lane| || {
        names.iter().map(|(name, long)| {
            let sha = if *long { &long_sha } else { &short_sha };
            lane::part_action(black_box(name), black_box(sha)) as usize
        }).sum()
    });

    if cell == "M" {
        let calls = 100_000;
        let headers: Vec<_> = (0..calls).map(|k| {
            let offset = k as i64;
            let total = offset + 2_000;
            let header = match k % 10 {
                0 => format!("junk {offset}"),
                1 => format!("bytes {offset}-0/{total}x"),
                2 => format!(" \tbytes 00{offset}-100/{total}\r\n"),
                _ => format!("bytes {offset}-100/{total}"),
            };
            (header, offset, total)
        }).collect();
        measure_both!("range_ok", rounds, calls, |lane| || {
            headers.iter().map(|(header, offset, total)| {
                usize::from(lane::range_ok(black_box(header), black_box(*offset), black_box(*total)))
            }).sum()
        });
        let calls = 100_000;
        measure_both!("space_tiny", rounds, calls, |lane| || {
            (0..calls).map(|k| lane::space_verdict(
                black_box((k % 2) as i64 * 3_000_000), black_box(1_000_000), black_box(k as i64),
            ) as usize).sum()
        });
        let paths = ["x.tar.gz", "x.zip"];
        measure_both!("archive_tiny", rounds, calls, |lane| || {
            (0..calls).map(|k| lane::archive_ext_code(black_box(paths[k % 2])) as usize).sum()
        });
        let platforms = ["linux-arm64", "darwin-arm64"];
        measure_both!("linux_tiny", rounds, calls, |lane| || {
            (0..calls).map(|k| usize::from(lane::linux_job(black_box(platforms[k % 2])))).sum()
        });
    } else {
        let paths: Vec<_> = (0..1_024).map(|k| {
            let suffix = if k % 2 == 0 { ".TAR.GZ" } else { ".tar.gx" };
            format!("{k:04}{}{suffix}", "x".repeat(3989))
        }).collect();
        measure_both!("archive_long", rounds, paths.len(), |lane| || {
            paths.iter().map(|path| lane::archive_ext_code(black_box(path)) as usize).sum()
        });
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                #[cfg(hand_only)]
                println!("{}", cases!(hand, line));
                #[cfg(not(hand_only))]
                println!("{}\t{}", cases!(hand, line), cases!(sol, line));
            }
        }
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases FILE | perf ROUNDS CELL"),
    }
}
