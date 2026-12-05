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
    fn word(&mut self) -> &'a str {
        self.0.next().expect("missing case token")
    }

    fn number(&mut self) -> i64 {
        self.word().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.number() == 1
    }
}

fn decode(word: &str) -> String {
    let hex = if word == "-" { "" } else { word };
    assert_eq!(hex.len() % 2, 0);
    String::from_utf8(
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect(),
    )
    .unwrap()
}

fn numbers(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut w = Words($line.split_ascii_whitespace());
        let output = match w.word() {
            "T" => numbers(&[
                $lane::undecided_poll_ms(),
                $lane::undecided_max_polls(),
                $lane::recovery_undecided_ms(),
                $lane::recovery_undecided_max(),
            ]),
            "A" => $lane::action_code(
                w.flag(), w.flag(), w.number(), w.flag(), w.flag(), w.flag(),
            ).to_string(),
            "I" => $lane::ingest_code(w.flag(), w.flag(), w.flag(), w.flag()).to_string(),
            "C" => $lane::connector_code(
                w.flag(), w.flag(), w.flag(), w.flag(), w.flag(),
            ).to_string(),
            "D" => {
                let has_cwd = w.flag();
                let cwd = decode(w.word());
                u8::from($lane::connector_uses_cwd(has_cwd, &cwd)).to_string()
            }
            "S" => $lane::settle_step(w.number(), w.flag(), w.number()).to_string(),
            "R" => numbers($lane::recovery_step(w.number(), w.number()).as_slice()),
            tag => panic!("unknown case {tag}"),
        };
        assert!(w.0.next().is_none(), "extra case tokens");
        output
    }};
}

fn measure<T>(output: &mut [T], call: &impl Fn(usize) -> T) -> (u128, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for (i, result) in output.iter_mut().enumerate() {
        *result = black_box(call(i));
    }
    let elapsed = start.elapsed().as_nanos();
    (elapsed, ALLOCS.load(Ordering::Relaxed) - before)
}

fn perf<T: Copy + Default + Eq + std::fmt::Debug>(
    name: &str,
    rounds: usize,
    hand: impl Fn(usize) -> T,
    pruv: impl Fn(usize) -> T,
) {
    const CALLS: usize = 1_000_000;
    let mut results = [vec![T::default(); CALLS], vec![T::default(); CALLS]];
    let mut samples = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    for round in 0..rounds {
        for lane in [round % 2, 1 - round % 2] {
            let sample = if lane == 0 {
                measure(&mut results[lane], &hand)
            } else {
                measure(&mut results[lane], &pruv)
            };
            samples[lane].push(sample);
        }
        assert_eq!(results[0], results[1], "{name} differs in round {round}");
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

fn action_inputs(i: usize) -> (bool, bool, i64, bool, bool, bool) {
    let bits = i / 3;
    black_box((
        bits & 1 != 0, bits & 2 != 0, (i % 3) as i64,
        bits & 4 != 0, bits & 8 != 0, bits & 16 != 0,
    ))
}

fn recovery_inputs(i: usize) -> (i64, i64) {
    black_box(((i % 3) as i64, ((i / 3) % 7) as i64))
}

#[cfg(not(hand_only))]
fn run_perf(rounds: usize, cell: &str) {
    assert_eq!(cell, "M");
    perf("action_code", rounds, |i| {
        let (item, script, kind, paused, done, once) = action_inputs(i);
        hand::action_code(item, script, kind, paused, done, once)
    }, |i| {
        let (item, script, kind, paused, done, once) = action_inputs(i);
        sol::action_code(item, script, kind, paused, done, once)
    });
    perf("recovery_step", rounds, |i| {
        let (state, old_polls) = recovery_inputs(i);
        let output = black_box(hand::recovery_step(state, old_polls));
        <[i64; 2]>::try_from(output.as_slice()).unwrap()
    }, |i| {
        let (state, old_polls) = recovery_inputs(i);
        let output = black_box(sol::recovery_step(state, old_polls));
        <[i64; 2]>::try_from(output.as_slice()).unwrap()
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
