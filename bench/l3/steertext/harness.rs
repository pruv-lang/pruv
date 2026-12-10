#![allow(dead_code)]
// `cases` prints `<hand>|<pruv>` per stdin row; `perf <rounds>` times both lanes and counts allocations and peak heap;
// `mem <lane>` runs one lane once (run.py reads its max RSS). run.py fills @SOL@ and @HAND@.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn words(value: &str) -> Vec<&str> {
    if value == "-" { Vec::new() } else { value.split(',').collect() }
}

// packets (rows and the `-1` / `-2` answer text) exist only here
macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::$m as m;
            pub fn page(p: m::Page) -> String {
                let next = match p.next_units { Some(u) => u as i64, None => -1 };
                format!("{},{},{},{}", p.start_byte, p.end_byte, p.start_units, next)
            }
            pub fn direct(r: Option<usize>) -> i64 { match r { Some(i) => i as i64, None => -1 } }
            pub fn retry(r: m::Retry) -> i64 {
                match r { m::Retry::Lost => -1, m::Retry::Waiting => -2, m::Retry::Created(i) => i as i64 }
            }
            pub fn source(w: &str) -> m::Source {
                match w { "0" => m::Source::Missing, "1" => m::Source::Pending, "2" => m::Source::Ready, _ => panic!("source") }
            }
            // each word is `<was_before><same_lineage>`
            pub fn candidates(w: &[&str]) -> Vec<m::Candidate> {
                w.iter().map(|x| m::Candidate { was_before: &x[0..1] == "1", same_lineage: &x[1..2] == "1" }).collect()
            }
        }
    };
}
lane!(h, hand);
lane!(s, sol);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    match w[0] {
        "G" => {
            let (text, offset): (String, usize) = (string(w[1]), w[2].parse().unwrap());
            format!("{}|{}", h::page(hand::page_bounds(&text, offset)), s::page(sol::page_bounds(&text, offset)))
        }
        "D" => {
            let matches: Vec<bool> = words(w[1]).iter().map(|x| *x == "1").collect();
            format!("{}|{}", h::direct(hand::direct_pick(&matches)), s::direct(sol::direct_pick(&matches)))
        }
        "R" => {
            let list = words(w[2]);
            format!("{}|{}", h::retry(hand::retry_pick(h::source(w[1]), &h::candidates(&list))),
                s::retry(sol::retry_pick(s::source(w[1]), &s::candidates(&list))))
        }
        _ => panic!("unknown case {}", w[0]),
    }
}

fn measure(only: Option<&str>, name: &str, rounds: usize, calls: usize, call: impl Fn() -> i64) {
    if only.is_some_and(|o| o != name) { return; }
    let mut samples = Vec::with_capacity(rounds);
    let mut sum = 0;
    black_box(call());
    let allocs = ALLOCS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        sum = 0;
        for _ in 0..calls { sum += black_box(call()); }
        samples.push(start.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - allocs) / rounds as u64;
    let peak = PEAK.load(Ordering::Relaxed) - live;
    samples.sort_unstable();
    let median = samples[rounds / 2];
    println!("{{\"lane\":\"{name}\",\"calls\":{calls},\"median_ns\":{median},\"allocs\":{allocs},\"peak\":{peak},\"check\":{sum}}}");
}

fn perf(rounds: usize, only: Option<&str>) {
    // L: 1 MiB of astral characters (4 bytes, 2 units each), offset in the middle; M: 40 KB, first page.
    let big: String = "\u{1f600}".repeat(262_144);
    let mid: String = "a\u{10000}b".repeat(8_000);
    let matches: Vec<bool> = (0..8).map(|i| i == 7).collect();
    macro_rules! lanes {
        ($m:ident, $c:ident) => {
            let list: Vec<$m::Candidate> = (0..8).map(|i| $m::Candidate { was_before: i < 7, same_lineage: true }).collect();
            measure(only, concat!("page_bounds_L_", stringify!($m)), rounds, 50,
                || { let p = $m::page_bounds(black_box(&big), black_box(262_144)); p.end_byte as i64 + p.next_units.map_or(-1, |u| u as i64) });
            measure(only, concat!("page_bounds_M_", stringify!($m)), rounds, 2_000,
                || { let p = $m::page_bounds(black_box(&mid), 0); p.end_byte as i64 + p.next_units.map_or(-1, |u| u as i64) });
            measure(only, concat!("direct_pick_tiny_", stringify!($m)), rounds, 2_000_000,
                || $c::direct($m::direct_pick(black_box(&matches))));
            measure(only, concat!("retry_pick_tiny_", stringify!($m)), rounds, 2_000_000,
                || $c::retry($m::retry_pick(black_box($m::Source::Ready), black_box(&list))));
        };
    }
    lanes!(hand, h);
    lanes!(sol, s);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                println!("{}", case(&line.unwrap()));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), None),
        "mem" => perf(1, Some(&args[2])),
        _ => panic!("usage: cases | perf <rounds> | mem <lane>"),
    }
}
