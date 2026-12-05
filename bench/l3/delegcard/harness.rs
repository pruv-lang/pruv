#[path = "hand/delegcard.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
#[cfg(not(hand_only))]
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
#[cfg(not(hand_only))]
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(p, layout, size) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl<'a> Wire<'a> {
    fn word(&mut self) -> &'a str { self.0.next().expect("missing wire field") }
    fn number(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.word() {
            "0" => false,
            "1" => true,
            other => panic!("invalid flag {other}"),
        }
    }
    fn numbers(&mut self) -> Vec<i64> {
        let count = self.number();
        (0..count).map(|_| self.number()).collect()
    }
    fn flags(&mut self) -> Vec<bool> {
        let count = self.number();
        (0..count).map(|_| self.flag()).collect()
    }
    fn string(&mut self) -> String {
        let hex = self.word();
        if hex == "-" { return String::new(); }
        assert_eq!(hex.len() % 2, 0);
        String::from_utf8((0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()).unwrap()
    }
}

macro_rules! cases {
    ($name:ident, $m:ident) => {
        fn $name(line: &str) -> String {
            let mut w = Wire(line.split_whitespace());
            let out = match w.word() {
                "split" | "line" => {
                    let input = w.string();
                    let r = if line.starts_with("split ") {
                        $m::split_tag_range(&input)
                    } else {
                        $m::first_line_range(&input)
                    };
                    format!("{} {}", r.first, r.last)
                }
                "long" => $m::long_ms(w.flag(), w.number()).to_string(),
                "warn" => $m::warn_ms(w.flag(), w.flag(), w.number(), w.flag(), w.number()).to_string(),
                "ended" => $m::ended_code(w.number(), w.number(), w.flag()).to_string(),
                "deadline" => $m::deadline_code(w.flag(), w.number()).to_string(),
                "running" => $m::running_code(w.flag(), w.number(), w.number(), w.number()).to_string(),
                "state" => {
                    let r = $m::state_parts(w.number(), w.number(), w.flag(),
                        w.flag(), w.number(), w.flag(), w.number(),
                        w.flag(), w.flag(), w.flag(), w.number());
                    format!("{} {} {}", r.label, r.took_ms, u8::from(r.exit_suffix))
                }
                "correction" => u8::from($m::correction_pending(w.flag(), w.flag())).to_string(),
                "active" => u8::from($m::active(w.number())).to_string(),
                "steer" => $m::steer_state_code(w.number()).to_string(),
                "wait" => $m::wait_reason(&w.numbers(), &w.numbers(), &w.numbers(),
                    &w.numbers(), &w.numbers(), &w.flags(), w.number(), w.number()).to_string(),
                "delivery" => $m::delivery_code(w.number(), w.flag(), w.flag(), w.flag(), w.flag(),
                    &w.flags(), &w.numbers(), &w.numbers(), &w.numbers(), &w.numbers(),
                    &w.numbers(), &w.numbers(), &w.numbers(), &w.numbers(), &w.numbers(),
                    &w.numbers(), &w.numbers(), &w.flags(), w.number(), w.number()).to_string(),
                "usage" => {
                    let (input, known, cached) = (w.number(), w.flag(), w.number());
                    let new_input = if known && cached <= input { $m::usage_fresh(input, cached) } else { input };
                    format!("{} {} {}", $m::usage_code(input, known, cached),
                        $m::usage_title_code(input, known, cached), new_input)
                }
                "fresh" => $m::usage_fresh(w.number(), w.number()).to_string(),
                other => panic!("unknown case {other}"),
            };
            assert!(w.0.next().is_none(), "extra fixture fields");
            out
        }
    };
}

cases!(hand_case, hand);
#[cfg(not(hand_only))]
cases!(pruv_case, pruv);

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    const L: i64 = 10_000;
    const M: usize = 100_000;
    let ids: Vec<_> = (0..L).collect();
    let ends: Vec<_> = (1..=L).collect();
    let statuses = vec![0; L as usize];
    let delegation_turns = vec![L - 1; L as usize];
    let canceled = vec![true; L as usize];
    let flags = vec![false; L as usize];
    let tags = ["Model (1M context)", "한😀\u{2028}(가\n나)", "name (nested())", " x\u{3000}()"];
    macro_rules! delivery {
        ($m:ident) => {{
            for _ in 0..100 {
                black_box($m::delivery_code(1, false, false, false, true,
                    black_box(&flags), black_box(&ids), black_box(&ends),
                    black_box(&statuses), black_box(&ids), black_box(&ends), black_box(&ids),
                    black_box(&ids), black_box(&statuses), black_box(&ids), black_box(&delegation_turns),
                    black_box(&statuses), black_box(&canceled), black_box(L), black_box(L - 1)));
            }
        }};
    }
    macro_rules! split {
        ($m:ident) => {{
            for i in 0..M {
                let r = $m::split_tag_range(black_box(tags[i % tags.len()]));
                black_box((r.first, r.last));
            }
        }};
    }
    measure("delivery_code L", rounds, || delivery!(hand), || delivery!(pruv));
    measure("split_tag_range M", rounds, || split!(hand), || split!(pruv));
}

#[cfg(not(hand_only))]
fn measure(label: &str, rounds: usize, hand: impl Fn(), pruv: impl Fn()) {
    let mut measurements = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut allocations = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let functions: [&dyn Fn(); 2] = [&hand, &pruv];
    for round in 0..rounds {
        for lane in [round % 2, (round + 1) % 2] {
            let before = ALLOCS.load(Relaxed);
            let start = Instant::now();
            functions[lane]();
            let ns = start.elapsed().as_nanos();
            let allocs = ALLOCS.load(Relaxed) - before;
            measurements[lane].push(ns);
            allocations[lane].push(allocs);
        }
    }
    for lane in 0..2 {
        measurements[lane].sort_unstable();
        allocations[lane].sort_unstable();
    }
    let lower = (rounds - 1) / 2;
    let upper = rounds / 2;
    let time = |lane: usize| (measurements[lane][lower] as f64 + measurements[lane][upper] as f64) / 2.0;
    let allocs = |lane: usize| (allocations[lane][lower] as f64 + allocations[lane][upper] as f64) / 2.0;
    let (h, p) = (time(0), time(1));
    println!("{label}: median {p} ns Pruv / {h} ns hand = {:.3}, median allocations/round {}/{}",
        p / h.max(1.0), allocs(1), allocs(0));
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let input = args.next().unwrap();
    #[cfg(not(hand_only))]
    if lane == "perf" {
        perf(input.parse().unwrap());
        return;
    }
    let run = match lane.as_str() {
        "hand" => hand_case,
        #[cfg(not(hand_only))]
        "pruv" => pruv_case,
        _ => panic!("unknown lane {lane}"),
    };
    for line in std::fs::read_to_string(input).unwrap().lines() {
        println!("{}", run(line));
    }
}
