#![allow(dead_code, unused_imports)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        System.dealloc(p, layout)
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(p, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn number<'a>(words: &mut impl Iterator<Item = &'a str>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

/// Returns "hand|pruv" (or only hand under hand_only) for one case line.
fn run(line: &str) -> String {
    let mut words = line.split_whitespace();
    let kind = words.next().unwrap();
    macro_rules! both {
        ($call:ident($($arg:expr),* $(,)?)) => {{
            let h = hand::$call($($arg),*) as i64;
            #[cfg(hand_only)]
            let result = h.to_string();
            #[cfg(not(hand_only))]
            let result = {
                let p = pruv::$call($($arg),*) as i64;
                format!("{h}|{p}")
            };
            result
        }};
    }
    match kind {
        "K" => match number(&mut words) {
            0 => both!(interval_ms()),
            1 => both!(startup_delay_ms()),
            2 => both!(soon_ms()),
            3 => both!(max_failures()),
            4 => both!(retry_ms()),
            index => panic!("bad constant index {index}"),
        },
        "E" => {
            let f: [i64; 5] = std::array::from_fn(|_| number(&mut words));
            both!(eligible(f[0] != 0, f[1] != 0, f[2] != 0, f[3] != 0, f[4] != 0))
        }
        "S" | "N" => {
            let has = number(&mut words) != 0;
            let version = decode(words.next().unwrap());
            let count = number(&mut words);
            let target = decode(words.next().unwrap());
            if kind == "S" {
                both!(stopped_by_failures(has, &version, count, &target))
            } else {
                both!(next_failure(has, &version, count, &target))
            }
        }
        "B" => {
            let f: [i64; 4] = std::array::from_fn(|_| number(&mut words));
            both!(block_of(f[0] != 0, f[1] != 0, f[2] != 0, f[3]))
        }
        "H" => {
            let f: [i64; 7] = std::array::from_fn(|_| number(&mut words));
            both!(hold_code(f[0], f[1], f[2], f[3], f[4], f[5], f[6] != 0))
        }
        "C" => {
            let f: [i64; 5] = std::array::from_fn(|_| number(&mut words));
            both!(settle_class(f[0], f[1] != 0, f[2] != 0, f[3], f[4] != 0))
        }
        "R" => {
            let rows = decode(words.next().unwrap());
            both!(replay_failures(&rows))
        }
        _ => panic!("bad case kind {kind}"),
    }
}

fn cases() {
    for line in io::stdin().lock().lines() {
        println!("{}", run(&line.unwrap()));
    }
}

fn measure<T>(reps: usize, mut f: impl FnMut() -> T) -> (u128, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..reps {
        black_box(f());
    }
    (start.elapsed().as_nanos(), ALLOCS.load(Ordering::Relaxed) - before)
}

#[cfg(not(hand_only))]
fn perf(rounds: usize, reps: usize) {
    use std::fmt::Write;

    // Cycle 20 versions in ten-row groups, with resets, holds and repeated failures.
    let mut rows = String::new();
    let outcomes = ['u', 'f', 'h', 'f', 'f', 'h', 'u', 'f', 'f', 'h'];
    for i in 0..200_000 {
        writeln!(rows, "1.2.{} {}", (i / outcomes.len()) % 20, outcomes[i % outcomes.len()]).unwrap();
    }
    let rows = rows.as_str();
    let version = "1.2.3-beta.4";
    assert_eq!(hand::replay_failures(rows), pruv::replay_failures(rows));

    macro_rules! lane_run {
        ($lane:ident, $cell:expr, $per:expr) => {
            match $cell {
                "replay_failures_M" => measure($per, || $lane::replay_failures(black_box(rows))),
                "block_of_tiny" => measure($per, || {
                    let (batch, busy, conflict, children) = black_box((false, false, true, 1i64));
                    $lane::block_of(batch, busy, conflict, children)
                }),
                "stopped_by_failures_S" => measure($per, || {
                    let (has, failed, count, latest) = black_box((true, version, 2i64, version));
                    $lane::stopped_by_failures(has, failed, count, latest)
                }),
                _ => unreachable!(),
            }
        };
    }
    for round in 0..rounds {
        for cell in ["replay_failures_M", "block_of_tiny", "stopped_by_failures_S"] {
            let per = if cell == "block_of_tiny" { reps * 100 } else { reps };
            let (h, p);
            if round % 2 == 0 {
                h = lane_run!(hand, cell, per);
                p = lane_run!(pruv, cell, per);
            } else {
                p = lane_run!(pruv, cell, per);
                h = lane_run!(hand, cell, per);
            }
            for (lane, (ns, allocs)) in [("hand", h), ("pruv", p)] {
                println!("{cell} {lane} {} {}", ns as f64 / per as f64, allocs as f64 / per as f64);
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases | perf <rounds> <reps>"),
    }
}
