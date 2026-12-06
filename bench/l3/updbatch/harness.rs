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

// ENGINE_IDS has ten engines
const NE: usize = 10;

struct Words<'a>(std::str::SplitAsciiWhitespace<'a>);

impl<'a> Words<'a> {
    fn number(&mut self) -> i64 {
        self.0.next().expect("missing case token").parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.number() == 1
    }
}

fn bits(mask: i64) -> Vec<i64> {
    (0..NE).map(|i| (mask >> i) & 1).collect()
}

fn join(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut w = Words($line.split_ascii_whitespace());
        let tag = w.0.next().unwrap();
        let output = match tag {
            "G" => {
                let closing = w.flag();
                let on = w.flag();
                $lane::item_gate(closing, on).to_string()
            }
            "F" => {
                let failed = w.flag();
                let code = w.number();
                let code = if code >= 1 { code } else { 0 };
                $lane::item_final(failed, code).to_string()
            }
            "S" => {
                let active = w.flag();
                let busy = w.number();
                let has_list = w.flag();
                let on = bits(w.number());
                let app = bits(w.number());
                let listed = bits(w.number());
                let newer = bits(w.number());
                let targets = $lane::batch_targets(&on, &app, &listed, has_list, &newer);
                let targets = targets.as_slice();
                let verdict = $lane::start_verdict(active, busy != 0, targets.len() as i64);
                if verdict == 0 { format!("0:{}", join(targets)) } else { format!("{verdict}:-") }
            }
            "V" => {
                let on = w.flag();
                let by = w.number();
                let newer = w.flag();
                let busy = w.flag();
                $lane::view_class(on, if by == 1 || by == 2 { by } else { 0 }, newer, busy).to_string()
            }
            "C" => {
                let running = w.number();
                let queued = w.number();
                let mut states: Vec<i64> = w.0.by_ref().map(|t| t.parse().unwrap()).collect();
                states.extend(std::iter::repeat(1).take(running as usize));
                states.extend(std::iter::repeat(0).take(queued as usize));
                join($lane::cancel_marks(&states).as_slice())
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

fn xorshift(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

#[cfg(not(hand_only))]
fn run_perf(rounds: usize, cell: &str) {
    assert_eq!(cell, "M");
    // item_gate + item_final tiny loop (smoke only)
    perf("item_tiny", rounds, || {
        let mut sum = 0u64;
        for i in 0..1_000_000usize {
            let i = black_box(i);
            sum = sum.wrapping_mul(31).wrapping_add(hand::item_gate(i & 1 != 0, i & 2 != 0) as u64);
            sum = sum.wrapping_mul(31).wrapping_add(hand::item_final(i & 4 != 0, (i >> 3) as i64 % 8) as u64);
        }
        sum
    }, || {
        let mut sum = 0u64;
        for i in 0..1_000_000usize {
            let i = black_box(i);
            sum = sum.wrapping_mul(31).wrapping_add(sol::item_gate(i & 1 != 0, i & 2 != 0) as u64);
            sum = sum.wrapping_mul(31).wrapping_add(sol::item_final(i & 4 != 0, (i >> 3) as i64 % 8) as u64);
        }
        sum
    });
    // batch_targets over 100k generated flag tables of ten engines
    let mut seed = 0x9e3779b97f4a7c15u64;
    let tables: Vec<[[i64; NE]; 4]> = (0..100_000)
        .map(|_| {
            let mut t = [[0i64; NE]; 4];
            for row in t.iter_mut() {
                let r = xorshift(&mut seed);
                for (i, cell) in row.iter_mut().enumerate() {
                    *cell = ((r >> i) & 1) as i64;
                }
            }
            t
        })
        .collect();
    perf("batch_targets", rounds, || {
        let mut sum = 0u64;
        for (i, t) in tables.iter().enumerate() {
            let out = hand::batch_targets(&t[0], &t[1], &t[2], i & 1 != 0, &t[3]);
            for v in out.as_slice() { sum = sum.wrapping_mul(31).wrapping_add(*v as u64 + 1); }
        }
        sum
    }, || {
        let mut sum = 0u64;
        for (i, t) in tables.iter().enumerate() {
            let out = sol::batch_targets(&t[0], &t[1], &t[2], i & 1 != 0, &t[3]);
            for v in out.as_slice() { sum = sum.wrapping_mul(31).wrapping_add(*v as u64 + 1); }
        }
        sum
    });
    // cancel_marks L: 200 calls over 8192 states
    let states: Vec<i64> = (0..8192).map(|_| (xorshift(&mut seed) % 7) as i64).collect();
    perf("cancel_marks", rounds, || {
        let mut sum = 0u64;
        for _ in 0..200 {
            let out = hand::cancel_marks(black_box(&states));
            sum = sum.wrapping_add(out.as_slice().iter().map(|v| *v as u64).sum::<u64>());
        }
        sum
    }, || {
        let mut sum = 0u64;
        for _ in 0..200 {
            let out = sol::cancel_marks(black_box(&states));
            sum = sum.wrapping_add(out.as_slice().iter().map(|v| *v as u64).sum::<u64>());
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
