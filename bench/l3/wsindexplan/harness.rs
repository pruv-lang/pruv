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
        "M" => {
            let pending = decode(words.next().unwrap());
            let hidden = words.next().unwrap().parse().unwrap();
            let rebuild = words.next().unwrap().parse().unwrap();
            let add = decode(words.next().unwrap());
            let f = nums(words);
            out = both!(merge_events(&pending, hidden, rebuild, &add, f[0], f[1]));
        }
        "C" => {
            let f = nums(words);
            out = both_i!(classify(f[0], f[1], f[2], f[3], f[4], f[5], f[6]));
        }
        "P" => {
            let f = nums(words);
            out = both_i!(plain_needed(f[0], f[1], f[2], f[3]));
        }
        "V" => {
            let f = nums(words);
            out = both_i!(over_limit(f[0], f[1]));
        }
        "U" => {
            let f = nums(words);
            out = both_i!(usable(f[0], f[1], f[2]));
        }
        "R" => {
            let keys = decode(words.next().unwrap());
            let relative = decode(words.next().unwrap());
            out = both!(remove_tree_pick(&keys, &relative));
        }
        "D" => {
            let relative = decode(words.next().unwrap());
            out = both!(put_dirs(&relative));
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
    let pending: String = (0..400).map(|i| format!("dir/name-{i:04}\n")).collect();
    let add: String = (250..550).map(|i| format!("dir/name-{i:04}\n")).collect();
    let prefix = "project/src";
    let keys: String = (0..20_000)
        .map(|i| format!("{}/{i:05}-workspace.txt\n", if i % 2 == 0 { prefix } else { "project/lib" }))
        .collect();
    let visited = 18_001;
    let limit = 20_000;
    assert_eq!(hand::merge_events(&pending, 0, 0, &add, 0, 0).as_slice(),
               pruv::merge_events(&pending, 0, 0, &add, 0, 0).as_slice());
    assert_eq!(hand::remove_tree_pick(&keys, prefix).as_slice(), pruv::remove_tree_pick(&keys, prefix).as_slice());
    assert_eq!(hand::over_limit(visited, limit), pruv::over_limit(visited, limit));
    for round in 0..rounds {
        for cell in ["merge_events L", "remove_tree_pick L", "over_limit tiny"] {
            let hand_run = |c: &str| -> (u128, u64) {
                match c {
                    "merge_events L" => measure(reps, || hand::merge_events(black_box(&pending), 0, 0, black_box(&add), 0, 0)),
                    "remove_tree_pick L" => measure(reps, || hand::remove_tree_pick(black_box(&keys), black_box(prefix))),
                    _ => measure(reps * 100, || hand::over_limit(black_box(visited), black_box(limit))),
                }
            };
            let pruv_run = |c: &str| -> (u128, u64) {
                match c {
                    "merge_events L" => measure(reps, || pruv::merge_events(black_box(&pending), 0, 0, black_box(&add), 0, 0)),
                    "remove_tree_pick L" => measure(reps, || pruv::remove_tree_pick(black_box(&keys), black_box(prefix))),
                    _ => measure(reps * 100, || pruv::over_limit(black_box(visited), black_box(limit))),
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
            let per = if cell == "over_limit tiny" { reps * 100 } else { reps };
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
