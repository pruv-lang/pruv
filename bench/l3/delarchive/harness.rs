#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }
}
#[global_allocator]
static ALLOCATOR: Counter = Counter;

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl Input<'_> {
    fn integer(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }

    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn integers(&mut self) -> Vec<i64> {
        (0..self.integer()).map(|_| self.integer()).collect()
    }

    fn strings(&mut self) -> Vec<String> {
        (0..self.integer()).map(|_| self.string()).collect()
    }
}

fn show(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(" ")
}

macro_rules! calls {
    ($name:ident ( $($arg:expr),* $(,)? )) => {{
        let h = hand::$name($($arg),*);
        let p = pruv::$name($($arg),*);
        (h, p)
    }};
}
macro_rules! scalar {
    ($name:ident ( $($arg:expr),* $(,)? )) => {{
        let (h, p) = calls!($name($($arg),*));
        ((h as i64).to_string(), (p as i64).to_string())
    }};
}

macro_rules! columns {
    ($name:ident ( $($arg:expr),* $(,)? )) => {{
        let (h, p) = calls!($name($($arg),*));
        (show(h.as_slice()), show(p.as_slice()))
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut input = Input(line.split_whitespace());
        let (hand, pruv) = match input.0.next().unwrap() {
            "chars" => scalar!(task_preview_chars()),
            "pending" => {
                let canceled = input.integer() != 0;
                let delivered = input.integer() != 0;
                let corrected = input.integer() != 0;
                let correction_delivered = input.integer() != 0;
                scalar!(delivery_pending(canceled, delivered, corrected, correction_delivered))
            }
            "cell" => {
                let (reply, partial) = (input.string(), input.string());
                scalar!(movable_mask(&reply, &partial))
            }
            "end" => {
                let task = input.string();
                scalar!(task_preview_end(&task))
            }
            "read" => {
                let (mask, archived) = (input.integer(), input.integer() != 0);
                scalar!(read_before(mask, archived))
            }
            "marks" => {
                let (mask, prior) = (input.integer(), input.integer());
                scalar!(archived_flags(mask, prior))
            }
            "movable" => {
                let (status, flags) = (input.integer(), input.integer());
                let (id, delivered, correction) = (input.string(), input.string(), input.string());
                let (rd, rt) = (input.strings(), input.strings());
                scalar!(movable(status, flags, &id, &delivered, &correction, &rd, &rt))
            }
            "turns" => {
                let (turns, except) = (input.strings(), input.string());
                columns!(running_turn_rows(&turns, &except))
            }
            "keep" => {
                let (sessions, ends, ids) = (input.strings(), input.integers(), input.strings());
                columns!(keep_delegation_rows(&sessions, &ends, &ids))
            }
            "pick" => {
                let (temporary, error) = (input.integer() != 0, input.integer() != 0);
                let (status, flags, ids) = (input.integers(), input.integers(), input.strings());
                let (delivered, correction) = (input.strings(), input.strings());
                let (result, partial, activity) = (input.strings(), input.strings(), input.integers());
                let (off, reply, att_partial) = (input.integers(), input.strings(), input.strings());
                let (task, rd, rt) = (input.strings(), input.strings(), input.strings());
                columns!(pick(temporary, error, &status, &flags, &ids, &delivered, &correction,
                    &result, &partial, &activity, &off, &reply, &att_partial, &task, &rd, &rt))
            }
            "merge" => {
                let (before, before_ids, before_mask) = (input.integer(), input.strings(), input.integers());
                let (mask, ids, reply, partial) = (input.integer(), input.strings(), input.strings(), input.strings());
                columns!(merge_mask(before, &before_ids, &before_mask, mask, &ids, &reply, &partial))
            }
            other => panic!("unknown operation {other}"),
        };
        assert!(input.0.next().is_none());
        println!("{hand}|{pruv}");
    }
}

fn measure<H, P>(name: &str, rounds: usize, calls: usize, hand: impl Fn() -> H, pruv: impl Fn() -> P) {
    fn sample<T>(calls: usize, f: &impl Fn() -> T) -> (u128, usize) {
        let start = Instant::now();
        let before = ALLOCS.load(Relaxed);
        for _ in 0..calls { black_box(f()); }
        (start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before)
    }
    let (mut h, mut p) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        let (hs, ps) = if round % 2 == 0 {
            (sample(calls, &hand), sample(calls, &pruv))
        } else {
            let ps = sample(calls, &pruv);
            (sample(calls, &hand), ps)
        };
        h.push(hs);
        p.push(ps);
    }
    h.sort_unstable();
    p.sort_unstable();
    let (ht, ha) = h[rounds / 2];
    let (pt, pa) = p[rounds / 2];
    println!("{name} hand {:.1} ns/call Pruv {:.1} ns/call ratio {:.3} allocations/round {ha}/{pa} (hand/Pruv)",
        ht as f64 / calls as f64, pt as f64 / calls as f64, pt as f64 / ht.max(1) as f64);
}

fn perf(cell: &str, rounds: usize, n: usize, running: usize, calls: usize) {
    let ids: Vec<_> = (0..n).map(|i| format!("d{i}")).collect();
    let rd: Vec<_> = (0..running).map(|i| format!("d{}", 3 * i)).collect();
    let rt: Vec<_> = (0..running).map(|i| format!("t{}", 5 * i)).collect();
    match cell {
        "movable" => {
            let hand = || hand::movable(1, 0, black_box("d2"), "done", "", &rd, &rt);
            let pruv = || pruv::movable(1, 0, black_box("d2"), "done", "", &rd, &rt);
            assert_eq!(hand(), pruv());
            measure(cell, rounds, calls, hand, pruv);
        }
        "pick" => {
            let status = vec![1; n];
            let flags = vec![0; n];
            let delivered: Vec<_> = (0..n).map(|i| format!("t{i}")).collect();
            let empty = vec![String::new(); n];
            let result = vec!["result".to_owned(); n];
            let activity = vec![0; n];
            let off: Vec<_> = (0..=n as i64).collect();
            let task = vec!["한".repeat(301); n];
            macro_rules! pick {
                ($m:ident) => {
                    $m::pick(false, false, &status, &flags, black_box(&ids), &delivered, &empty,
                        &result, &empty, &activity, &off, &empty, &result, &task, &rd, &rt)
                };
            }
            assert_eq!(pick!(hand).as_slice(), pick!(pruv).as_slice());
            measure(cell, rounds, calls, || pick!(hand), || pick!(pruv));
        }
        "merge_mask" => {
            let before = ids[..n / 2].to_vec();
            let before_mask = vec![2; before.len()];
            let partial = vec![String::new(); n];
            let reply = vec!["reply".to_owned(); n];
            macro_rules! merge {
                ($m:ident) => {
                    $m::merge_mask(8, &before, &before_mask, 8, black_box(&ids), &reply, &partial)
                };
            }
            assert_eq!(merge!(hand).as_slice(), merge!(pruv).as_slice());
            measure(cell, rounds, calls, || merge!(hand), || merge!(pruv));
        }
        _ => panic!("unknown perf cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(&args[2], args[3].parse().unwrap(), args[4].parse().unwrap(),
            args[5].parse().unwrap(), args[6].parse().unwrap()),
        other => panic!("unknown mode {other}"),
    }
}
