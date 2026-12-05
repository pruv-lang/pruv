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
        number(self.word())
    }

    fn flag(&mut self) -> bool {
        self.number() == 1
    }
}

fn number(word: &str) -> i64 {
    match word {
        "~" | "#" | "f" => -1,
        _ => word.parse().unwrap(),
    }
}

fn decode(word: &str) -> String {
    let hex = if matches!(word, "-" | "~" | "#") { "" } else { word };
    assert_eq!(hex.len() % 2, 0);
    String::from_utf8(
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect(),
    )
    .unwrap()
}


macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut w = Words($line.split_ascii_whitespace());
        let value = match w.word() {
            "N" => i64::from($lane::count_ok(w.number())),
            "I" => i64::from($lane::identifier_ok(&decode(w.word()))),
            "H" => i64::from($lane::hash_ok(&decode(w.word()))),
            "V" => $lane::next_revision(w.number()),
            "S" => $lane::save_draft_code(w.number(), w.number(), w.number(), w.flag()),
            "C" => $lane::clear_if_sent(w.flag(), w.number(), w.number(), w.flag()),
            "P" => $lane::prepare_code(
                &decode(w.word()), &decode(w.word()), &decode(w.word()), w.flag(),
                &decode(w.word()), w.number(), w.number(), w.number(), w.flag(),
                w.flag(), w.number(), w.number(), w.flag(), &decode(w.word()),
            ),
            "L" => i64::from($lane::list_args_ok(&decode(w.word()), &decode(w.word()))),
            "B" => i64::from($lane::list_all_args_ok(&decode(w.word()))),
            "R" => i64::from($lane::read_args_ok(&decode(w.word()), &decode(w.word()))),
            "F" => i64::from($lane::prepared_row_ok(
                &decode(w.word()), &decode(w.word()), &decode(w.word()), &decode(w.word()),
                w.number(), w.flag(),
            )),
            "G" => {
                let row_host = decode(w.word());
                w.word(); // Row session is irrelevant to list-all.
                let host = decode(w.word());
                w.word();
                i64::from($lane::prepared_all_row_ok(&row_host, &host, w.number(), w.flag()))
            }
            "D" => i64::from($lane::discard_ok(w.flag(), w.number(), w.flag())),
            "W" => i64::from($lane::withdraw_ok(w.flag(), w.number(), w.flag())),
            "M" => {
                let found = w.flag();
                w.number(); // Dismissal does not consult the state.
                i64::from($lane::dismiss_ok(found, w.flag(), w.flag()))
            }
            "J" => {
                let host = decode(w.word());
                let boot = w.number();
                w.flag(); // The host normalizes the singleton string to a Vec.
                let ids: Vec<String> = w.0.by_ref().map(decode).collect();
                i64::from($lane::dispatch_args_ok(&host, boot, &ids))
            }
            "T" => $lane::dispatch_step(w.flag(), w.number()),
            "U" => $lane::dispatch_all(&w.0.by_ref().map(number).collect::<Vec<_>>()),
            "A" => $lane::accept_code(
                w.flag(), w.flag(), w.number(), w.flag(), &decode(w.word()), &decode(w.word()),
            ),
            "E" => $lane::complete_code(
                w.flag(), w.number(), w.flag(), &decode(w.word()), &decode(w.word()),
            ),
            tag => panic!("unknown case {tag}"),
        };
        assert!(w.0.next().is_none(), "extra case tokens");
        value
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

#[cfg(not(hand_only))]
fn run_perf(rounds: usize, cell: &str) {
    assert_eq!(cell, "M");
    let accept = |i: usize| black_box((
        i & 1 == 0, i & 2 == 0, (i % 9) as i64, i & 4 == 0,
        ["", "run-a", "run-b"][i % 3], ["", "run-a", "다른 실행"][i / 3 % 3],
    ));
    let id = |i: usize| black_box([
        "abcdef00-0000-0000-0000-000000000001",
        "ABCDEF00-0000-0000-0000-000000000001",
        "abcdef00-0000-0000-0000-00000000000g",
        "",
    ][i % 4]);
    perf("accept_code", rounds, |i| {
        let (found, session, state, rebind, exec, row_exec) = accept(i);
        hand::accept_code(found, session, state, rebind, exec, row_exec)
    }, |i| {
        let (found, session, state, rebind, exec, row_exec) = accept(i);
        sol::accept_code(found, session, state, rebind, exec, row_exec)
    });
    perf("identifier_ok", rounds, |i| hand::identifier_ok(id(i)), |i| sol::identifier_ok(id(i)));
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
