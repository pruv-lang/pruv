#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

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

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc_zeroed(layout)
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

struct Words<'a>(std::str::SplitAsciiWhitespace<'a>);

impl<'a> Words<'a> {
    fn number(&mut self) -> i64 {
        self.0.next().expect("missing case token").parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.number() == 1
    }
}

// The host: an oldest-first log of tab numbers. It finds the position, asks `note_plan` and applies the plan.
macro_rules! note_log {
    ($lane:ident, $ids:expr) => {{
        let mut log: Vec<i64> = Vec::new();
        for &id in $ids.iter() {
            let pos = log.iter().position(|&x| x == id).map_or(-1, |p| p as i64);
            match $lane::note_plan(pos, log.len() as i64) {
                0 => log.push(id),
                1 => { log.remove(pos as usize); log.push(id); }
                2 => { log.push(id); log.remove(0); }
                other => panic!("plan {other}"),
            }
        }
        let max = *$ids.iter().max().unwrap();
        let present: Vec<String> = (0..=max).filter(|i| log.contains(i)).map(|i| i.to_string()).collect();
        present.join(",")
    }};
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut w = Words($line.split_ascii_whitespace());
        let tag = w.0.next().unwrap();
        let output = match tag {
            "N" => {
                let ids: Vec<i64> = w.0.by_ref().map(|t| t.parse().unwrap()).collect();
                note_log!($lane, ids)
            }
            "R" => $lane::session_source(w.flag(), w.flag()).to_string(),
            "U" => {
                let has_record = w.flag();
                let same = w.flag();
                $lane::unusable_code(has_record, same, w.number()).to_string()
            }
            "T" => {
                let closed = w.flag();
                let same = w.flag();
                let owner = w.flag();
                let shared = w.flag();
                u8::from($lane::tab_usable(closed, same, owner, shared)).to_string()
            }
            "D" => {
                let usable = w.flag();
                let op = w.number();
                let has_url = w.flag();
                let kind = w.number();
                let allows = w.flag();
                let in_folder = w.flag();
                let has_output = w.flag();
                let in_output = w.flag();
                let _suspended = w.flag();
                $lane::tab_denied(usable, op, has_url, kind, allows, in_folder, has_output, in_output).to_string()
            }
            tag => panic!("unknown case {tag}"),
        };
        output
    }};
}

fn measure(call: &impl Fn() -> u64) -> (u128, u64, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    let sum = black_box(call());
    let elapsed = start.elapsed().as_nanos();
    (elapsed, ALLOCS.load(Ordering::Relaxed) - before, sum)
}

fn perf(name: &str, rounds: usize, hand: impl Fn() -> u64, pruv: impl Fn() -> u64) {
    let mut samples = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    for round in 0..rounds {
        let mut sums = [0u64; 2];
        for lane in [round % 2, 1 - round % 2] {
            let sample = if lane == 0 { measure(&hand) } else { measure(&pruv) };
            sums[lane] = sample.2;
            samples[lane].push((sample.0, sample.1));
        }
        assert_eq!(sums[0], sums[1], "{name} differs in round {round}");
    }
    for (lane, samples) in ["hand", "pruv"].into_iter().zip(samples.iter_mut()) {
        samples.sort_unstable();
        let lo = samples.iter().map(|sample| sample.1).min().unwrap();
        let hi = samples.iter().map(|sample| sample.1).max().unwrap();
        let low_ns = samples[(rounds - 1) / 2].0;
        let high_ns = samples[rounds / 2].0;
        println!("{name} {lane} {} {lo} {hi}", (low_ns + high_ns) / 2);
    }
}

#[cfg(not(hand_only))]
macro_rules! denied_word {
    ($lane:ident, $w:expr) => {{
        let w: u32 = $w;
        $lane::tab_denied(w & 1 != 0, ((w >> 1) % 5) as i64, w & 16 != 0, ((w >> 5) % 3) as i64,
                          w & 128 != 0, w & 256 != 0, w & 512 != 0, w & 1024 != 0) as u64
    }};
}

#[cfg(not(hand_only))]
fn run_perf(rounds: usize, cell: &str) {
    assert_eq!(cell, "M");
    // tab_denied tiny loop (smoke only)
    perf("denied_tiny", rounds, || {
        let mut sum = 0u64;
        for i in 0..1_000_000u32 {
            sum = sum.wrapping_mul(31).wrapping_add(denied_word!(hand, black_box(i)));
        }
        sum
    }, || {
        let mut sum = 0u64;
        for i in 0..1_000_000u32 {
            sum = sum.wrapping_mul(31).wrapping_add(denied_word!(sol, black_box(i)));
        }
        sum
    });
    // tab_denied over 100k generated flag words
    let mut seed = 0x9e3779b97f4a7c15u64;
    let words: Vec<u32> = (0..100_000)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 20) as u32
        })
        .collect();
    perf("denied_words", rounds, || {
        let mut sum = 0u64;
        for &word in black_box(&words) {
            sum = sum.wrapping_mul(31).wrapping_add(denied_word!(hand, word));
        }
        sum
    }, || {
        let mut sum = 0u64;
        for &word in black_box(&words) {
            sum = sum.wrapping_mul(31).wrapping_add(denied_word!(sol, word));
        }
        sum
    });
    // note_plan / unusable_code / tab_usable tiny loop (smoke only)
    perf("plan_tiny", rounds, || {
        let mut sum = 0u64;
        for i in 0..1_000_000u32 {
            let i = black_box(i);
            sum = sum.wrapping_mul(31).wrapping_add(hand::note_plan(((i / 201) as i64 % ((i % 201) as i64 + 1)) - 1, (i % 201) as i64) as u64);
            sum = sum.wrapping_mul(31).wrapping_add(hand::unusable_code(i & 1 != 0, i & 2 != 0, (i >> 2) as i64 % 6) as u64);
            sum = sum.wrapping_mul(31).wrapping_add(hand::tab_usable(i & 1 != 0, i & 2 != 0, i & 4 != 0, i & 8 != 0) as u64);
        }
        sum
    }, || {
        let mut sum = 0u64;
        for i in 0..1_000_000u32 {
            let i = black_box(i);
            sum = sum.wrapping_mul(31).wrapping_add(sol::note_plan(((i / 201) as i64 % ((i % 201) as i64 + 1)) - 1, (i % 201) as i64) as u64);
            sum = sum.wrapping_mul(31).wrapping_add(sol::unusable_code(i & 1 != 0, i & 2 != 0, (i >> 2) as i64 % 6) as u64);
            sum = sum.wrapping_mul(31).wrapping_add(sol::tab_usable(i & 1 != 0, i & 2 != 0, i & 4 != 0, i & 8 != 0) as u64);
        }
        sum
    });
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let input = std::fs::read_to_string(&args[2]).unwrap();
            for line in input.lines() {
                #[cfg(hand_only)]
                println!("{}", case!(hand, line));
                #[cfg(not(hand_only))]
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        #[cfg(not(hand_only))]
        "perf" => run_perf(args[2].parse().unwrap(), &args[3]),
        mode => panic!("unknown mode {mode}"),
    }
}
