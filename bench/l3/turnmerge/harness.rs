#![allow(dead_code)]
#[path = "hand/turnmerge.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "generated.rs"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};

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
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn flags(word: &str) -> Vec<bool> {
    if let Some(count) = word.strip_prefix('+') {
        return vec![true; count.parse().unwrap()];
    }
    word.bytes().map(|b| b == b'1').collect()
}

fn ids(words: &mut std::str::SplitWhitespace<'_>) -> Vec<String> {
    let count = words.next().unwrap().parse().unwrap();
    (0..count).map(|_| {
        let word = words.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }).collect()
}

struct Merge {
    given: bool,
    received: Vec<String>,
    order: Vec<String>,
    kept: Vec<String>,
}

impl Merge {
    fn parse(words: &mut std::str::SplitWhitespace<'_>) -> Self {
        Self {
            given: words.next().unwrap() == "1",
            received: ids(words),
            order: ids(words),
            kept: ids(words),
        }
    }
}

fn wire(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

// Vec<i64> and the LLVM binding's PruvOwned<i64> both expose as_slice().
macro_rules! lane {
    ($port:ident, $line:expr) => {{
        let mut words = $line.split_whitespace();
        match words.next().unwrap() {
            "K" => wire(&[$port::turn_diff_known_max(), $port::record_diff_known_max()]),
            "T" => wire($port::known_turns(&flags(words.next().unwrap())).as_slice()),
            "R" => {
                let del = $port::known_records(&flags(words.next().unwrap()));
                let comp = $port::known_records(&flags(words.next().unwrap()));
                format!("{};{}", wire(del.as_slice()), wire(comp.as_slice()))
            }
            "M" => {
                let session = words.next().unwrap() == "1";
                let m = Merge::parse(&mut words);
                wire($port::merge_turns(session, m.given, &m.received, &m.order, &m.kept).as_slice())
            }
            kind @ ("A" | "D") => {
                let d = Merge::parse(&mut words);
                let del = $port::merge_array(d.given, &d.received, &d.order, &d.kept);
                let del = del.as_slice();
                if kind == "A" {
                    wire(del)
                } else {
                    let c = Merge::parse(&mut words);
                    let comp = $port::merge_array(c.given, &c.received, &c.order, &c.kept);
                    let comp = comp.as_slice();
                    let result = $port::record_diff_result(del[0], comp[0]);
                    format!("{};{};{result}", wire(del), wire(comp))
                }
            }
            kind => panic!("unknown case {kind}"),
        }
    }};
}

#[cfg(not(hand_only))]
fn measure<T>(reps: usize, mut call: impl FnMut() -> T) -> (u128, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = std::time::Instant::now();
    for _ in 0..reps {
        std::hint::black_box(call());
    }
    (start.elapsed().as_nanos(), ALLOCS.load(Ordering::Relaxed) - before)
}

#[cfg(not(hand_only))]
fn smoke<H, P>(cell: &str, rounds: usize, reps: usize, mut hand: impl FnMut() -> H,
               mut pruv: impl FnMut() -> P) {
    for round in 0..rounds {
        let (h, p) = if round % 2 == 0 {
            (measure(reps, &mut hand), measure(reps, &mut pruv))
        } else {
            let p = measure(reps, &mut pruv);
            (measure(reps, &mut hand), p)
        };
        for (lane, (ns, allocs)) in [("hand", h), ("pruv", p)] {
            println!("{cell} {lane} {ns} {allocs}");
        }
    }
}

#[cfg(not(hand_only))]
fn perf(rounds: usize, reps: usize) {
    use std::hint::black_box;
    for (cell, n) in [("known_turns/M", 200), ("known_turns/L", 5000)] {
        let has_sig: Vec<_> = (0..n).map(|i| i % 7 != 0).collect();
        smoke(cell, rounds, reps,
              || hand::known_turns(black_box(has_sig.as_slice())),
              || pruv::known_turns(black_box(has_sig.as_slice())));
    }
    for (cell, n) in [("merge_turns/M", 50), ("merge_turns/L", 2000)] {
        let order: Vec<_> = (0..n).map(|i| format!("turn-{i}")).collect();
        let kept = order[..n - 3].to_vec();
        let received = order[n - 3..].to_vec();
        smoke(cell, rounds, reps,
              || hand::merge_turns(true, true, black_box(&received), black_box(&order), black_box(&kept)),
              || pruv::merge_turns(true, true, black_box(&received), black_box(&order), black_box(&kept)));
    }
    smoke("record_diff_result/tiny", rounds, reps,
          || hand::record_diff_result(black_box(1), black_box(0)),
          || pruv::record_diff_result(black_box(1), black_box(0)));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                let hand = lane!(hand, line);
                #[cfg(hand_only)]
                println!("{hand}");
                #[cfg(not(hand_only))]
                println!("{hand}|{}", lane!(pruv, line));
            }
        }
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases | perf <rounds> <reps>"),
    }
}
