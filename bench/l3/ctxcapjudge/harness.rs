#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitAsciiWhitespace;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

struct Args<'a>(SplitAsciiWhitespace<'a>);

impl Args<'_> {
    fn num(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.num() != 0
    }

    fn text(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
            .collect();
        String::from_utf8(bytes).unwrap()
    }

    fn column<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.num()).map(|_| read(self)).collect()
    }

    /// -1 is JS null / undefined; token counts are never negative.
    fn count(&mut self) -> Option<u64> {
        u64::try_from(self.num()).ok()
    }

    fn optional(&mut self) -> Option<i64> {
        let has = self.flag();
        let value = self.num();
        has.then_some(value)
    }
}

// The fixture packets: how typed values become numbers and back, once per lane.
macro_rules! packets {
    ($name:ident, $lane:ident) => {
        mod $name {
            use super::{$lane as lane, Args};
            use std::str::SplitAsciiWhitespace;

            fn stored(value: i64) -> lane::Stored {
                match value {
                    -1 => lane::Stored::Inherit,
                    0 => lane::Stored::Off,
                    n => lane::Stored::Tokens(n as u64),
                }
            }

            fn stored_code(value: lane::Stored) -> i64 {
                match value {
                    lane::Stored::Inherit => -1,
                    lane::Stored::Off => 0,
                    lane::Stored::Tokens(n) => n as i64,
                }
            }

            fn count(value: Option<u64>) -> i64 {
                value.map_or(-1, |n| n as i64)
            }

            fn index(value: Option<usize>) -> i64 {
                value.map_or(-1, |n| n as i64)
            }

            fn layer(a: &mut Args) -> lane::Stored {
                let start = a.num() as usize;
                let chain = a.column(|a| {
                    let parent = usize::try_from(a.num()).ok();
                    lane::Layer { parent, stored: stored(a.num()) }
                });
                let project = stored(a.num());
                lane::session_layer(start, &chain, project)
            }

            pub fn run(op: &str, words: SplitAsciiWhitespace) -> i64 {
                let mut a = Args(words);
                let output = match op {
                    "context_cap_tokens" => lane::context_cap_tokens() as i64,
                    "auto_compact_default" => lane::auto_compact_default() as i64,
                    "legacy_percent_0" => lane::legacy_percent_0(),
                    "legacy_tokens_0" => lane::legacy_tokens_0() as i64,
                    "legacy_percent_1" => lane::legacy_percent_1(),
                    "legacy_tokens_1" => lane::legacy_tokens_1() as i64,
                    "session_layer" => stored_code(layer(&mut a)),
                    "session_effective" => {
                        let global = stored(a.num());
                        count(lane::effective(global, layer(&mut a)))
                    }
                    "effective" => count(lane::effective(stored(a.num()), stored(a.num()))),
                    "to_phone" => match lane::to_phone(a.count()) {
                        None => -1,
                        Some(lane::Percent::P50) => 50,
                        Some(lane::Percent::P70) => 70,
                    },
                    "from_phone" => count(lane::from_phone(a.optional())),
                    "of_request" => {
                        let kind = if a.flag() { lane::BodyKind::Tokens } else { lane::BodyKind::Percent };
                        count(lane::of_request(kind, a.count(), a.optional()))
                    }
                    "context_level" => match lane::context_level(a.num() as u64, a.count()) {
                        lane::Level::Ok => 0,
                        lane::Level::Over => 1,
                        lane::Level::Cap => 2,
                    },
                    "last_exec" => index(lane::last_exec(&a.column(Args::flag))),
                    "last_max" => index(lane::last_max(&a.column(Args::flag), &a.column(Args::flag), &a.column(Args::flag))),
                    "compacted_already" => i64::from(lane::compacted_already(
                        &a.column(Args::text), &a.column(Args::flag), &a.column(Args::text),
                        &a.column(Args::flag), &a.text(), &a.text(),
                    )),
                    "at_cap" => i64::from(lane::at_cap(a.flag(), a.flag(), a.flag(), a.flag(), a.flag())),
                    "after_compaction" => i64::from(lane::after_compaction(
                        a.flag(), a.flag(), a.flag(), a.flag(), a.flag(), a.flag(), a.flag(),
                    )),
                    "cap_fast_reject" => i64::from(lane::cap_fast_reject(
                        a.flag(), a.count(), a.flag(), &a.column(Args::text),
                        &a.column(Args::flag), &a.text(),
                    )),
                    "cap_full" => i64::from(lane::cap_full(a.count())),
                    "drain_now" => i64::from(lane::drain_now(a.flag(), a.flag())),
                    op => panic!("Unknown operation: {op}"),
                };
                assert!(a.0.next().is_none(), "unexpected fixture arguments");
                output
            }
        }
    };
}
packets!(hand_packets, hand);
packets!(pruv_packets, pruv);

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_ascii_whitespace();
        let op = words.next().unwrap();
        println!("{}|{}", hand_packets::run(op, words.clone()), pruv_packets::run(op, words));
    }
}

fn time(cell: &str, rounds: usize, mut call: impl FnMut()) {
    call();
    let mut times = Vec::with_capacity(rounds);
    let allocs = ALLOCS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        call();
        times.push(start.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - allocs) / rounds;
    let peak = PEAK.load(Ordering::Relaxed) - live;
    times.sort_unstable();
    println!("perf {cell} {} {allocs} {peak}", times[rounds / 2]);
}

macro_rules! perf_lane {
    ($name:ident, $lane:ident) => {
        fn $name(rounds: usize) {
            let threads = vec!["thread-0".to_owned(); 100_000];
            let after_ids = vec!["turn-00".to_owned(); threads.len()];
            let not_summary = vec![true; threads.len()];
            let auto_failed = vec![false; threads.len()];
            let rec_after = vec!["turn-00".to_owned(); 10_000];
            let rec_completed = vec![true; rec_after.len()];
            time("compacted_already", rounds, || {
                assert!(!black_box($lane::compacted_already(
                    black_box(&threads), black_box(&not_summary), black_box(&after_ids),
                    black_box(&auto_failed), black_box("thread-1"), black_box("turn-01"),
                )));
            });
            time("cap_fast_reject", rounds, || {
                assert!(black_box($lane::cap_fast_reject(
                    black_box(true), black_box(Some(249999)), black_box(true),
                    black_box(&rec_after), black_box(&rec_completed), black_box("turn-01"),
                )));
            });
            time("context_level", rounds, || {
                for i in 0..1_000_000u64 {
                    black_box($lane::context_level(black_box(i % 300001), black_box(Some(150000))));
                }
            });
            // The value sits on the last node, so every call walks the whole chain.
            for (cell, n) in [("layer_1", 1usize), ("layer_8", 8), ("layer_64", 64)] {
                let chain: Vec<$lane::Layer> = (0..n).map(|i| $lane::Layer {
                    parent: (i + 1 < n).then_some(i + 1),
                    stored: if i + 1 < n { $lane::Stored::Inherit } else { $lane::Stored::Tokens(200000) },
                }).collect();
                time(cell, rounds, || {
                    for _ in 0..1_000_000 {
                        black_box($lane::session_layer(black_box(0), black_box(&chain), black_box($lane::Stored::Off)));
                    }
                });
            }
        }
    };
}
perf_lane!(perf_hand, hand);
perf_lane!(perf_pruv, pruv);

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => match args[2].as_str() {
            "hand" => perf_hand(args[3].parse().unwrap()),
            "pruv" => perf_pruv(args[3].parse().unwrap()),
            other => panic!("Unknown lane: {other}"),
        },
        other => panic!("Unknown mode: {other}"),
    }
}
