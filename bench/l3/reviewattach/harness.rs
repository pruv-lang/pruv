#[path = "hand/reviewattach.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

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
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn unhex(word: &str) -> String {
    if word == "-" { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    String::from_utf8((0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn column<T>(word: &str, parse: impl FnMut(&str) -> T) -> Vec<T> {
    let items = word.strip_prefix('v').unwrap();
    if items.is_empty() { Vec::new() } else { items.split(',').map(parse).collect() }
}

fn csv(items: impl IntoIterator<Item = impl ToString>) -> String {
    items.into_iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

macro_rules! case {
    ($lane:ident, $input:expr) => {{
        let words: Vec<_> = $input.split_whitespace().collect();
        let number = |i: usize| words[i].parse::<i64>().unwrap();
        let strings = |i: usize| column(words[i], unhex);
        let numbers = |i: usize| column(words[i], |x| x.parse::<i64>().unwrap());
        match words[0] {
            "S" => {
                let spans = $lane::line_spans(&unhex(words[1]), number(2) != 0);
                csv(spans.as_slice().iter().flat_map(|span| [span.lo, span.hi]))
            }
            "C" => {
                let (a, b, c, d) = $lane::context_of(number(1), number(2), number(3));
                csv([a, b, c, d])
            }
            "F" => $lane::find_unique(&unhex(words[1]), &unhex(words[2]), &strings(3), &strings(4)).to_string(),
            "R" => csv($lane::reattach(&unhex(words[1]), &strings(2), &strings(3), &numbers(4),
                                       &strings(5), &numbers(6), &numbers(7)).as_slice()),
            entry => panic!("unknown entry {entry}"),
        }
    }};
}

fn perf(cell: &str, iterations: usize, run_find: impl Fn(&str, &str, &Vec<String>, &Vec<String>) -> i64,
        run_attach: impl Fn(&str, &Vec<String>, &Vec<String>, &Vec<String>, &Vec<i64>, &Vec<i64>) -> u64) {
    let doc = if cell == "find-L" {
        "before\nneedle\nwrong\n".repeat(2000) + "before\nneedle\nafter"
    } else {
        (0..256).map(|i| format!("before\nline {i}\nafter\n")).collect()
    };
    let texts = (0..16).map(|i| format!("line {}", i * 11)).collect();
    let before = vec![String::from("before")];
    let after = vec![String::from("after")];
    let before_batch = vec![String::from("before"); 16];
    let after_batch = vec![String::from("after"); 16];
    let ends = (1..=16).collect();
    let statuses = vec![3; 16];
    let mut checksum = 0u64;
    let allocations = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..iterations {
        let value = match cell {
            "find-L" => run_find(black_box(&doc), "needle", &before, &after) as u64,
            "reattach-M" => run_attach(black_box(&doc), &texts, &before_batch, &after_batch, &ends, &statuses),
            _ => panic!("unknown performance cell {cell}"),
        };
        checksum = checksum.wrapping_add(black_box(value));
    }
    let ns = start.elapsed().as_nanos() as f64 / iterations as f64;
    let allocs = (ALLOCS.load(Ordering::Relaxed) - allocations) as f64 / iterations as f64;
    println!("{ns} {allocs} {checksum}");
}

fn fingerprint(items: &[i64]) -> u64 {
    items.iter().fold(0u64, |sum, item| sum.wrapping_mul(31).wrapping_add(*item as u64))
}

macro_rules! time_lane {
    ($lane:ident, $cell:expr, $iterations:expr) => {
        perf($cell, $iterations,
            |doc, text, before, after| $lane::find_unique(doc, text, before, after),
            |doc, texts, before, after, ends, statuses| {
                fingerprint($lane::reattach(doc, texts, before, ends, after, ends, statuses).as_slice())
            });
    };
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let lane = args[1].as_str();
    if let Some(cell) = args.get(2) {
        let iterations = args[3].parse().unwrap();
        match lane {
            "hand" => { time_lane!(hand, cell, iterations); }
            #[cfg(not(hand_only))]
            "pruv" => { time_lane!(solution, cell, iterations); }
            _ => panic!("unknown lane {lane}"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let result = match lane {
            "hand" => case!(hand, line),
            #[cfg(not(hand_only))]
            "pruv" => case!(solution, line),
            _ => panic!("unknown lane {lane}"),
        };
        println!("{result}");
    }
}
