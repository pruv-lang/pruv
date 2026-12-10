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
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(layout.size() as u64, Ordering::Relaxed) + layout.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[repr(C)]
struct Usage { times: [i64; 4], maxrss: i64, rest: [i64; 13] }
extern "C" { fn getrusage(who: i32, usage: *mut Usage) -> i32; }

fn max_rss_bytes() -> i64 {
    let mut usage = Usage { times: [0; 4], maxrss: 0, rest: [0; 13] };
    assert_eq!(unsafe { getrusage(0, &mut usage) }, 0);
    if cfg!(target_os = "macos") { usage.maxrss } else { usage.maxrss * 1024 }
}

fn decode(token: &str) -> String {
    if token == "~" {
        return String::new();
    }
    let bytes = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

// Enum verdicts become the judge's tokens only here: archive / part `1` / `0`, space `-` for None.
macro_rules! cases {
    ($lane:ident, $line:expr) => {{
        let fields: Vec<_> = $line.split_whitespace().collect();
        let text = |i: usize| decode(fields[i]);
        let num = |i: usize| fields[i].parse::<u64>().unwrap() as usize;
        let flag = |b: bool| u8::from(b).to_string();
        match fields[0] {
            "A" => flag(matches!($lane::archive_ext(&text(1)), $lane::ArchiveExt::TarGz)),
            "R" => flag($lane::range_ok(&text(1), num(2), num(3))),
            "P" => flag(matches!($lane::part_action(&text(1), &text(2)), $lane::PartAction::Delete)),
            "D" => flag($lane::part_reset(num(1), num(2))),
            "S" => match $lane::space_short_mib(num(1), num(2), num(3)) {
                Some(mib) => mib.to_string(),
                None => "-".to_string(),
            },
            "L" => flag($lane::linux_job(&text(1))),
            _ => panic!("unknown case"),
        }
    }};
}

// `lane` is "both" for timing (rounds alternate hand / Pruv) or one lane for a max-RSS process.
fn measure(name: &str, lane: &str, rounds: usize, calls: usize,
           mut hand: impl FnMut() -> usize, mut pruv: impl FnMut() -> usize) {
    if lane != "both" {
        black_box(if lane == "hand" { hand() } else { pruv() });
        return;
    }
    black_box(hand());
    black_box(pruv());
    let batches: [(&str, &mut dyn FnMut() -> usize); 2] = [("hand", &mut hand), ("pruv", &mut pruv)];
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut check = [0; 2];
    for round in 0..rounds {
        for turn in 0..2 {
            let k = (round + turn) % 2;
            let start = Instant::now();
            check[k] = black_box((batches[k].1)());
            times[k].push(start.elapsed().as_nanos());
        }
    }
    for k in 0..2 {
        // memory of one pass: allocation count and peak heap above the starting level
        let live = LIVE.load(Ordering::Relaxed);
        PEAK.store(live, Ordering::Relaxed);
        let before = ALLOCS.load(Ordering::Relaxed);
        black_box((batches[k].1)());
        let allocs = ALLOCS.load(Ordering::Relaxed) - before;
        let peak = PEAK.load(Ordering::Relaxed) - live;
        times[k].sort_unstable();
        let median = times[k][rounds / 2];
        let per_call = median as f64 / calls as f64;
        println!(
            "{{\"name\":\"{name}\",\"lane\":\"{}\",\"calls\":{calls},\"median_ns\":{median},\"per_call_ns\":{per_call},\"allocs_per_round\":{allocs},\"peak\":{peak},\"check\":{}}}",
            batches[k].0, check[k]
        );
    }
}

macro_rules! measure_both {
    ($name:expr, $lane_arg:expr, $rounds:expr, $calls:expr, |$lane:ident| $batch:expr) => {
        measure($name, $lane_arg, $rounds, $calls,
                { use crate::hand as $lane; $batch }, { use crate::sol as $lane; $batch })
    };
}

#[cfg(not(hand_only))]
fn perf(rounds: usize, cell: &str, which: &str) {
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
    measure_both!("part_action", which, rounds, name_calls, |lane| || {
        names.iter().map(|(name, long)| {
            let sha = if *long { &long_sha } else { &short_sha };
            usize::from(matches!(lane::part_action(black_box(name), black_box(sha)), lane::PartAction::Delete))
        }).sum()
    });

    if cell == "M" {
        let calls = 100_000;
        let headers: Vec<_> = (0..calls).map(|k| {
            let offset = k;
            let total = offset + 2_000;
            let header = match k % 10 {
                0 => format!("junk {offset}"),
                1 => format!("bytes {offset}-0/{total}x"),
                2 => format!(" \tbytes 00{offset}-100/{total}\r\n"),
                _ => format!("bytes {offset}-100/{total}"),
            };
            (header, offset, total)
        }).collect();
        measure_both!("range_ok", which, rounds, calls, |lane| || {
            headers.iter().map(|(header, offset, total)| {
                usize::from(lane::range_ok(black_box(header), black_box(*offset), black_box(*total)))
            }).sum()
        });
        let calls = 100_000;
        measure_both!("space_tiny", which, rounds, calls, |lane| || {
            (0..calls).map(|k| lane::space_short_mib(
                black_box((k % 2) * 3_000_000), black_box(1_000_000), black_box(k),
            ).unwrap_or(0)).sum()
        });
        let paths = ["x.tar.gz", "x.zip"];
        measure_both!("archive_tiny", which, rounds, calls, |lane| || {
            (0..calls).map(|k| usize::from(matches!(lane::archive_ext(black_box(paths[k % 2])), lane::ArchiveExt::TarGz))).sum()
        });
        let platforms = ["linux-arm64", "darwin-arm64"];
        measure_both!("linux_tiny", which, rounds, calls, |lane| || {
            (0..calls).map(|k| usize::from(lane::linux_job(black_box(platforms[k % 2])))).sum()
        });
    } else {
        let paths: Vec<_> = (0..1_024).map(|k| {
            let suffix = if k % 2 == 0 { ".TAR.GZ" } else { ".tar.gx" };
            format!("{k:04}{}{suffix}", "x".repeat(3989))
        }).collect();
        measure_both!("archive_long", which, rounds, paths.len(), |lane| || {
            paths.iter().map(|path| usize::from(matches!(lane::archive_ext(black_box(path)), lane::ArchiveExt::TarGz))).sum()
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
        "perf" => perf(args[2].parse().unwrap(), &args[3], "both"),
        #[cfg(not(hand_only))]
        "rss" => {
            // one pass of every row of the cell on one lane, in its own process
            perf(1, &args[2], &args[3]);
            println!("{}", max_rss_bytes());
        }
        _ => panic!("usage: cases FILE | perf ROUNDS CELL | rss CELL hand|pruv"),
    }
}
