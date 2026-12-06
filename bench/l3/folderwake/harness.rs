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

fn wire(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn nums<'a>(words: impl Iterator<Item = &'a str>) -> Vec<i64> {
    words.map(|w| w.parse().unwrap()).collect()
}

/// Returns "hand|pruv" (or only hand under hand_only) for one case line.
fn run(line: &str) -> String {
    let mut words = line.split_whitespace();
    let kind = words.next().unwrap();
    let out: (Vec<i64>, Vec<i64>);
    macro_rules! both {
        ($call:ident($($arg:expr),*)) => {{
            let h = hand::$call($($arg),*);
            #[cfg(not(hand_only))]
            let p = pruv::$call($($arg),*).as_slice().to_vec();
            #[cfg(hand_only)]
            let p = Vec::new();
            (h.as_slice().to_vec(), p)
        }};
    }
    macro_rules! both_i {
        ($call:ident($($arg:expr),*)) => {{
            let h = hand::$call($($arg),*);
            #[cfg(not(hand_only))]
            let p = pruv::$call($($arg),*);
            #[cfg(hand_only)]
            let p = 0;
            (vec![h], vec![p])
        }};
    }
    match kind {
        "O" => {
            let n: usize = words.next().unwrap().parse().unwrap();
            let created = nums(words);
            assert_eq!(created.len(), n);
            out = both!(wake_order(&created));
        }
        "S" => {
            let f = nums(words);
            out = both_i!(skip_code(f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8]));
        }
        "T" => {
            let f = nums(words);
            out = both_i!(target_code(f[0], f[1]));
        }
        "H" => {
            let has: i64 = words.next().unwrap().parse().unwrap();
            let id = decode(words.next().unwrap());
            let prefix = decode(words.next().unwrap());
            out = both!(hold_prefix(&id, has, &prefix));
        }
        "D" | "K" => {
            let n: usize = words.next().unwrap().parse().unwrap();
            let all = nums(words);
            let (mut ids, mut waiting) = (Vec::new(), Vec::new());
            for k in 0..n {
                ids.push(all[2 * k]);
                waiting.push(all[2 * k + 1]);
            }
            let item = all[2 * n];
            out = if kind == "D" { both!(queue_after_drop(&ids, &waiting, item)) } else { both!(queue_after_hold(&ids, &waiting, item)) };
        }
        _ => panic!("bad case kind {kind}"),
    }
    #[cfg(hand_only)]
    return wire(&out.0);
    #[cfg(not(hand_only))]
    return format!("{}|{}", wire(&out.0), wire(&out.1));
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
    // wake_order L: 200 waiters, times in a scrambled order with ties
    let created: Vec<i64> = (0..200).map(|i| ((i * 37) % 53) as i64 * 1000).collect();
    let id = format!("engine-update:codex-{}", "x".repeat(40));
    let prefix = "engine-update:";
    let tiny = [1i64, 0, 1, 0, 0, 0, 1, 0, 0];
    assert_eq!(hand::wake_order(&created).as_slice(), pruv::wake_order(&created).as_slice());
    assert_eq!(hand::hold_prefix(&id, 1, prefix).as_slice(), pruv::hold_prefix(&id, 1, prefix).as_slice());
    for round in 0..rounds {
        for cell in ["wake_order L", "hold_prefix M", "skip_code tiny"] {
            let hand_run = |c: &str| -> (u128, u64) {
                match c {
                    "wake_order L" => measure(reps, || hand::wake_order(black_box(&created))),
                    "hold_prefix M" => measure(reps, || hand::hold_prefix(black_box(&id), 1, black_box(prefix))),
                    _ => measure(reps * 100, || hand::skip_code(tiny[0], tiny[1], tiny[2], tiny[3], tiny[4], tiny[5], tiny[6], tiny[7], black_box(tiny[8]))),
                }
            };
            let pruv_run = |c: &str| -> (u128, u64) {
                match c {
                    "wake_order L" => measure(reps, || pruv::wake_order(black_box(&created))),
                    "hold_prefix M" => measure(reps, || pruv::hold_prefix(black_box(&id), 1, black_box(prefix))),
                    _ => measure(reps * 100, || pruv::skip_code(tiny[0], tiny[1], tiny[2], tiny[3], tiny[4], tiny[5], tiny[6], tiny[7], black_box(tiny[8]))),
                }
            };
            let (h, p);
            if round % 2 == 0 {
                h = hand_run(cell);
                p = pruv_run(cell);
            } else {
                p = pruv_run(cell);
                h = hand_run(cell);
            }
            let per = if cell == "skip_code tiny" { reps * 100 } else { reps };
            let tag = cell.replace(' ', "_");
            for (lane, (ns, allocs)) in [("hand", h), ("pruv", p)] {
                println!("{tag} {lane} {} {}", ns as f64 / per as f64, allocs as f64 / per as f64);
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
