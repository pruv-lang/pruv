#![allow(dead_code)]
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

// perf input limit; the cases get the limit that run.py reads from the cut Lair line
const PERF_MAX: usize = 4096;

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
    ($lane:ident, $line:expr, $max:expr) => {{
        let fields: Vec<_> = $line.split_whitespace().collect();
        let flag = |i: usize| fields[i] == "1";
        let style = || match fields[1] {
            "Posix" => $lane::Style::Posix,
            "Win32" => $lane::Style::Win32,
            other => panic!("style {other}"),
        };
        match fields[0] {
            "U" => u8::from(decode(fields[2]).is_some_and(|s| $lane::path_usable(&s, $max, style()))).to_string(),
            "L" => {
                let record = match fields[5] {
                    "Object" => $lane::RecordKind::Object,
                    "Array" => $lane::RecordKind::Array,
                    "Other" => $lane::RecordKind::Other,
                    other => panic!("record kind {other}"),
                };
                let accept = $lane::load_accepts(flag(2), flag(3), flag(4), record);
                let mut result = u8::from(accept).to_string();
                for token in &fields[6..] {
                    result.push('|');
                    let value = decode(token);
                    result.push_str(&hex(value.as_deref()
                        .filter(|s| accept && $lane::path_usable(s, $max, style()))));
                }
                result
            }
            "S" => {
                let value = decode(fields[2]);
                let before = decode(fields[3]);
                let (mut outcome, mut after, stored) = match $lane::set_verdict(&value, $max, style()) {
                    $lane::SetVerdict::Set => (0, value.as_deref(), true),
                    $lane::SetVerdict::Clear => (1, None, true),
                    $lane::SetVerdict::Reject => (2, before.as_deref(), false),
                };
                if stored && flag(4) {
                    after = match $lane::rollback(before.is_some()) {
                        $lane::Rollback::Restore => before.as_deref(),
                        $lane::Rollback::Delete => None,
                    };
                    outcome += 3;
                }
                format!("{outcome}|{}", hex(after))
            }
            "C" => {
                let message = decode(fields[1]);
                let code = decode(fields[2]);
                let cause = message.as_deref()
                    .and_then(|s| $lane::cause_head_end(s).map(|end| &s[..end]))
                    .or(code.as_deref()).unwrap_or("unknown error");
                hex(Some(cause))
            }
            _ => panic!("unknown case"),
        }
    }};
}

// `mem` runs one lane alone (ONLY = "name lane"), so that run.py can read the max RSS of that process.
static ONLY: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn measure(name: &str, lane: &str, rounds: usize, calls: usize, mut batch: impl FnMut() -> usize) {
    if ONLY.get().is_some_and(|only| *only != format!("{name} {lane}")) {
        return;
    }
    black_box(batch());
    let mut times = Vec::with_capacity(rounds);
    let mut check = 0;
    let start_allocs = ALLOCS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        check = black_box(batch());
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Ordering::Relaxed) - start_allocs;
    let peak = PEAK.load(Ordering::Relaxed) - live;
    times.sort_unstable();
    let median = times[rounds / 2];
    let per_call = median as f64 / calls as f64;
    let allocs_per_round = allocs as f64 / rounds as f64;
    println!(
        "{{\"name\":\"{name}\",\"lane\":\"{lane}\",\"calls\":{calls},\"median_ns\":{median},\"per_call_ns\":{per_call},\"allocs_per_round\":{allocs_per_round},\"peak_heap\":{peak},\"check\":{check}}}"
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
            let style = if k % 2 != 0 { lane::Style::Win32 } else { lane::Style::Posix };
            usize::from(lane::path_usable(black_box(&paths[k % 2]), black_box(PERF_MAX), black_box(style)))
        }).sum()
    });
    if cell == "L" {
        let messages: Vec<_> = (0..32)
            .map(|k| format!("E{k}: {}, discarded", "한😀".repeat(1024))).collect();
        measure_both!("cause_head_end", rounds, calls, |lane| || {
            (0..calls).map(|k| lane::cause_head_end(black_box(&messages[k % messages.len()])).unwrap_or(0)).sum()
        });
    }
    if cell == "M" {
        // built once, outside the timed loop
        let inputs = [None, Some(paths[0].clone()), Some("relative/path".to_string())];
        measure_both!("set_verdict", rounds, calls, |lane| || {
            (0..calls).map(|k| {
                match lane::set_verdict(black_box(&inputs[k % 3]), black_box(PERF_MAX), black_box(lane::Style::Posix)) {
                    lane::SetVerdict::Set => 0,
                    lane::SetVerdict::Clear => 1,
                    lane::SetVerdict::Reject => 2,
                }
            }).sum()
        });
        measure_both!("load_accepts", rounds, calls, |lane| || {
            (0..calls).map(|k| {
                let record = match k % 3 {
                    0 => lane::RecordKind::Object,
                    1 => lane::RecordKind::Array,
                    _ => lane::RecordKind::Other,
                };
                usize::from(lane::load_accepts(
                    black_box(k % 3 != 1), black_box(true), black_box(k % 5 != 0), black_box(record),
                ))
            }).sum()
        });
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let max: usize = args[3].parse().unwrap();
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                println!("{}\t{}", cases!(hand, line, max), cases!(sol, line, max));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        "mem" => {
            ONLY.set(format!("{} {}", args[3], args[4])).unwrap();
            perf(1, &args[2]);
        }
        _ => panic!("usage: cases FILE MAX | perf ROUNDS CELL | mem CELL NAME LANE"),
    }
}
