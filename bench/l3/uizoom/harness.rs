#![allow(dead_code, unused_imports)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const STEPS: [f64; 13] = [0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
const N_STEPS: i64 = STEPS.len() as i64;
const RESET: i64 = 5;

struct Entries {
    saved: fn(bool, bool, i64, i64) -> i64,
    step: fn(i64, i64, i64, i64) -> i64,
    set: fn(bool, i64) -> i64,
    change: fn(i64, i64) -> i64,
    action: fn(bool) -> bool,
}

macro_rules! entries {
    ($module:ident) => {
        Entries {
            saved: $module::zoom_saved_index,
            step: $module::zoom_step_index,
            set: $module::zoom_set_index,
            change: $module::zoom_change_plan,
            action: $module::zoom_action_steps,
        }
    };
}
const HAND: Entries = entries!(hand);
const PRUV: Entries = entries!(sol);

// Numeric tokens contain a finite JS number or "-" for a non-number.
fn lookup(token: &str) -> (bool, i64) {
    if token == "-" {
        return (false, -1);
    }
    let factor: f64 = token.parse().unwrap();
    let index = STEPS.iter().position(|&step| step == factor);
    (true, index.map_or(-1, |i| i as i64))
}

fn direction(n: &str) -> i64 {
    n.parse().unwrap()
}

fn browser_step(dir: i64) -> &'static str {
    match dir {
        1 => "in",
        -1 => "out",
        0 => "reset",
        _ => panic!("invalid zoom direction"),
    }
}

// Case columns: original file hex ("-" absent, "x" for empty), version flag,
// saved numeric token, operation, argument, browser mode.
fn model(entries: &Entries, fields: &[&str]) -> String {
    let [before, version, factor, op, arg, browser_mode] = fields else {
        panic!("expected six case fields");
    };
    let mut cache = None;
    let load = || {
        let (is_number, index) = lookup(factor);
        (entries.saved)(*version == "1", is_number, index, RESET)
    };
    let mut read = || *cache.get_or_insert_with(load);
    let mut applies = 0;
    let mut notifies = 0;
    let mut browser = "";
    let mut pending_save = false;
    let next = match *op {
        "get" => {
            read();
            None
        }
        "apply" => {
            read();
            applies += 1;
            None
        }
        "step" => Some((entries.step)(read(), direction(arg), N_STEPS, RESET)),
        "set" => {
            let (is_number, index) = lookup(arg);
            match (entries.set)(is_number, index) {
                -1 => None,
                index => Some(index),
            }
        }
        "action" => {
            let dir = direction(arg);
            if *browser_mode != "absent" {
                browser = browser_step(dir);
            }
            (entries.action)(*browser_mode == "true")
                .then(|| (entries.step)(read(), dir, N_STEPS, RESET))
        }
        _ => panic!("unknown zoom operation {op}"),
    };
    if let Some(next) = next {
        match (entries.change)(next, read()) {
            0 => {}
            1 => {
                cache = Some(next);
                pending_save = true;
                applies += 1;
                notifies += 1;
            }
            code => panic!("invalid change plan {code}"),
        }
    }
    // Flush writes only when dirty. Compare the canonical bytes to the input.
    let factor = STEPS[cache.unwrap_or_else(load) as usize];
    let saved = pending_save && {
        let text = format!(r#"{{"version":1,"zoomFactor":{factor}}}"#);
        text.len() * 2 != before.len()
            || text.bytes().zip(before.as_bytes().chunks_exact(2)).any(|(byte, hex)| {
                let hex = std::str::from_utf8(hex).unwrap();
                u8::from_str_radix(hex, 16).unwrap() != byte
            })
    };
    format!("{factor}|{applies}|{notifies}|{}|{browser}", u8::from(saved))
}

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn perf(rounds: usize, cell: &str) {
    assert!(rounds > 0);
    assert!(matches!(cell, "S" | "M"));
    let mut rng = 1u64;
    let count = if cell == "S" { 1024 } else { 100_000 };
    let states: Vec<_> = (0..count)
        .map(|_| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            ((rng % 13) as i64, ((rng >> 8) % 3) as i64 - 1, (rng >> 16) % 2 == 0)
        })
        .collect();
    let run = |entries: &Entries| {
        states.iter().fold(0u64, |sum, &state| {
            let (current, dir, consumed) = black_box(state);
            let value = if cell == "S" {
                (entries.step)(current, dir, N_STEPS, RESET)
            } else {
                let steps = (entries.action)(consumed);
                let next = if steps {
                    (entries.step)(current, dir, N_STEPS, RESET)
                } else {
                    current
                };
                next + N_STEPS * (entries.change)(next, current) + 2 * N_STEPS * i64::from(steps)
            };
            sum.wrapping_mul(31).wrapping_add(value as u64)
        })
    };
    let lanes = [("zoom_hand", &HAND), ("zoom_pruv", &PRUV)];
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut allocs = [0, 0];
    let mut checks = [0, 0];
    for (_, entries) in lanes {
        black_box(run(entries));
    }
    for round in 0..rounds {
        for offset in 0..2 {
            let lane = (round + offset) % 2;
            let before = ALLOCS.load(Ordering::Relaxed);
            let start = Instant::now();
            checks[lane] = black_box(run(lanes[lane].1));
            times[lane].push(start.elapsed().as_nanos());
            allocs[lane] += ALLOCS.load(Ordering::Relaxed) - before;
        }
    }
    for (i, (name, _)) in lanes.iter().enumerate() {
        times[i].sort_unstable();
        println!(
            r#"{{"lane":"{name}","n":"{cell}","median_ns":{},"allocs_per_round":{},"check":{}}}"#,
            times[i][rounds / 2], allocs[i] / rounds as u64, checks[i],
        );
    }
    assert_eq!(checks[0], checks[1], "perf checksum mismatch");
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                let fields: Vec<_> = line.split_whitespace().collect();
                println!("{}\t{}", model(&HAND, &fields), model(&PRUV, &fields));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <S|M>"),
    }
}
