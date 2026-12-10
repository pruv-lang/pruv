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
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn grew(size: usize) {
    ALLOCS.fetch_add(1, Ordering::Relaxed);
    let live = LIVE.fetch_add(size as u64, Ordering::Relaxed) + size as u64;
    PEAK.fetch_max(live, Ordering::Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        System.alloc_zeroed(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        grew(size);
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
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

    fn number(&mut self) -> usize {
        self.word().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.number() == 1
    }
}

fn decode(word: &str) -> String {
    let hex = if word == "-" || word == "absent" { "" } else { word };
    assert_eq!(hex.len() % 2, 0);
    String::from_utf8(
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect(),
    )
    .unwrap()
}

fn hex(text: &str) -> String {
    if text.is_empty() {
        return "-".into();
    }
    text.bytes().map(|b| format!("{b:02x}")).collect()
}

fn task(result: Option<bool>) -> String {
    result.map_or("none".into(), |enabled| enabled.to_string())
}

// Each lane has its own types; case words and perf indices become them only here.
macro_rules! lane {
    ($module:ident, $lane:ident) => {
        mod $module {
            use super::*;
            use super::$lane as m;

            fn wake(word: &str) -> m::Wake {
                match word {
                    "noscript" => m::Wake::NoScript,
                    "noon" => m::Wake::NoOn,
                    "webhook" => m::Wake::Webhook,
                    "connector" => m::Wake::Connector,
                    _ => panic!("unknown wake {word}"),
                }
            }

            fn repeat(word: &str) -> m::RepeatKind {
                match word {
                    "once" => m::RepeatKind::Once,
                    "github" => m::RepeatKind::Github,
                    "other" => m::RepeatKind::Other,
                    _ => panic!("unknown repeat {word}"),
                }
            }

            fn state(word: &str) -> m::SpendState {
                match word {
                    "spends" => m::SpendState::Spends,
                    "clear" => m::SpendState::Clear,
                    "undecided" => m::SpendState::Undecided,
                    _ => panic!("unknown state {word}"),
                }
            }

            fn facts(w: &mut Words) -> Option<m::ScheduleFacts> {
                let first = w.word();
                if first == "-" {
                    return None;
                }
                Some(m::ScheduleFacts {
                    wake: wake(first), repeat: repeat(w.word()),
                    paused: w.flag(), done: w.flag(), done_reason_once: w.flag(),
                })
            }

            fn verdict(settle: m::Settle) -> u8 {
                match settle {
                    m::Settle::Done(m::SendVerdict::Spends) => 0,
                    m::Settle::Done(m::SendVerdict::Clear) => 1,
                    m::Settle::Poll => 2,
                }
            }

            pub fn case(line: &str) -> String {
                let mut w = Words(line.split_ascii_whitespace());
                let output = match w.word() {
                    "T" => format!("{},{},{},{}", m::undecided_poll_ms(), m::undecided_max_polls(),
                                   m::recovery_undecided_ms(), m::recovery_undecided_max()),
                    "A" => task(m::action_task(facts(&mut w))),
                    "I" => task(m::ingest_task(facts(&mut w))),
                    "C" => task(m::connector_task(facts(&mut w))),
                    "D" => {
                        let cwd = decode(w.word());
                        hex(m::connector_cwd(&cwd, "/project"))
                    }
                    "S" => {
                        let now = state(w.word());
                        let closing = w.flag();
                        ["done spends", "done clear", "poll"][verdict(m::settle_step(now, closing, w.number())) as usize].into()
                    }
                    "R" => {
                        let now = state(w.word());
                        let old = match w.word() { "-" => None, n => Some(n.parse().unwrap()) };
                        m::recovery_step(now, old).map_or("none".into(), |n: usize| format!("some {n}"))
                    }
                    tag => panic!("unknown case {tag}"),
                };
                assert!(w.0.next().is_none(), "extra case tokens");
                output
            }

            // Perf inputs are unpacked from the call index; the port calls take the typed values.
            pub fn action(i: usize) -> Option<bool> {
                let bits = i / 3;
                let wake = [m::Wake::NoScript, m::Wake::NoOn, m::Wake::Webhook, m::Wake::Connector][bits & 3];
                let item = (bits & 32 == 0).then(|| m::ScheduleFacts {
                    wake,
                    repeat: [m::RepeatKind::Once, m::RepeatKind::Github, m::RepeatKind::Other][i % 3],
                    paused: bits & 4 != 0, done: bits & 8 != 0, done_reason_once: bits & 16 != 0,
                });
                m::action_task(black_box(item))
            }

            pub fn recovery(i: usize) -> Option<usize> {
                let now = [m::SpendState::Spends, m::SpendState::Clear, m::SpendState::Undecided][i % 3];
                let old = (i / 3) % 7;
                let (now, old) = black_box((now, (old != 0).then_some(old)));
                m::recovery_step(now, old)
            }

            pub fn settle(i: usize) -> u8 {
                let now = [m::SpendState::Spends, m::SpendState::Clear, m::SpendState::Undecided][i % 3];
                let (now, closing, polls) = black_box((now, i & 8 != 0, (i / 3) % 33));
                verdict(m::settle_step(now, closing, polls))
            }
        }
    };
}

lane!(hand_lane, hand);
#[cfg(not(hand_only))]
lane!(sol_lane, sol);

fn measure<T>(output: &mut [T], call: &impl Fn(usize) -> T) -> (u128, u64, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    let start = Instant::now();
    for (i, result) in output.iter_mut().enumerate() {
        *result = black_box(call(i));
    }
    let elapsed = start.elapsed().as_nanos();
    (elapsed, ALLOCS.load(Ordering::Relaxed) - before, PEAK.load(Ordering::Relaxed) - live)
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
        let peak = samples.iter().map(|sample| sample.2).max().unwrap();
        println!("{name} {lane} {} {lo} {hi} {peak}", (low_ns + high_ns) / 2);
    }
}

#[cfg(not(hand_only))]
fn run_perf(rounds: usize, cell: &str) {
    assert_eq!(cell, "M");
    perf("action_task", rounds, hand_lane::action, sol_lane::action);
    perf("recovery_step", rounds, hand_lane::recovery, sol_lane::recovery);
    perf("settle_step", rounds, hand_lane::settle, sol_lane::settle);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let input = std::fs::read_to_string(&args[2]).unwrap();
            for line in input.lines() {
                #[cfg(hand_only)]
                println!("{}", hand_lane::case(line));
                #[cfg(not(hand_only))]
                println!("{}\t{}", hand_lane::case(line), sol_lane::case(line));
            }
        }
        #[cfg(not(hand_only))]
        "perf" => run_perf(args[2].parse().unwrap(), &args[3]),
        mode => panic!("unknown mode {mode}"),
    }
}
