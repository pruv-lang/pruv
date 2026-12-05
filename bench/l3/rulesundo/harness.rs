#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::{FromStr, SplitWhitespace};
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

struct Input<'a>(SplitWhitespace<'a>);
impl Input<'_> {
    fn number<T: FromStr>(&mut self) -> T where T::Err: std::fmt::Debug {
        self.0.next().unwrap().parse().unwrap()
    }
    fn flag(&mut self) -> bool { self.number::<u8>() != 0 }
    fn text(&mut self) -> String {
        let token = self.0.next().unwrap();
        let bytes = (1..token.len()).step_by(2)
            .map(|i| u8::from_str_radix(&token[i..i+2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn list<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        let n = self.number::<usize>();
        (0..n).map(|_| read(self)).collect()
    }
}

macro_rules! both {
    ($name:ident($($arg:expr),*)) => {{
        let hand = hand::$name($($arg),*);
        let pruv = sol::$name($($arg),*);
        format!("{hand:?}|{pruv:?}")
    }};
}

macro_rules! both_vec {
    ($name:ident($($arg:expr),*)) => {{
        let hand = hand::$name($($arg),*);
        let pruv = sol::$name($($arg),*);
        format!("{hand:?}|{:?}", pruv.as_slice())
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut input = Input(line.split_whitespace());
        let result = match input.0.next().unwrap() {
        "has_path_of" => {
            let a0 = input.flag();
            let a1 = input.flag();
            let a2 = input.flag();
            both!(has_path_of(a0, a1, a2))
        }
        "before_revision" => {
            let a0 = input.flag();
            let a1 = input.flag();
            let a2 = input.number();
            both!(before_revision(a0, a1, a2))
        }
        "has_bom" => {
            let a0 = input.list(|r| r.number::<u8>());
            both!(has_bom(&a0))
        }
        "is_replace_link" => {
            let a0 = input.text();
            both!(is_replace_link(&a0))
        }
        "judge_file" => {
            let a0 = input.flag();
            let a1 = input.flag();
            let a2 = input.flag();
            let a3 = input.flag();
            let a4 = input.flag();
            let a5 = input.flag();
            let a6 = input.flag();
            let a7 = input.flag();
            let a8 = input.flag();
            let a9 = input.flag();
            both!(judge_file(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9))
        }
        "judge_common" => {
            let a0 = input.flag();
            let a1 = input.number();
            let a2 = input.number();
            let a3 = input.flag();
            let a4 = input.number();
            both!(judge_common(a0, a1, a2, a3, a4))
        }
        "restore_action" => {
            let a0 = input.flag();
            let a1 = input.flag();
            let a2 = input.flag();
            let a3 = input.flag();
            let a4 = input.flag();
            both!(restore_action(a0, a1, a2, a3, a4))
        }
        "write_code" => {
            let a0 = input.flag();
            let a1 = input.flag();
            both!(write_code(a0, a1))
        }
        "s1_write_code" => {
            let a0 = input.flag();
            let a1 = input.flag();
            both!(s1_write_code(a0, a1))
        }
        "staged_check" => {
            let a0 = input.flag();
            let a1 = input.flag();
            let a2 = input.flag();
            let a3 = input.flag();
            let a4 = input.flag();
            let a5 = input.flag();
            let a6 = input.flag();
            both!(staged_check(a0, a1, a2, a3, a4, a5, a6))
        }
        "already_saved" => {
            let a0 = input.flag();
            let a1 = input.number();
            let a2 = input.number();
            both!(already_saved(a0, a1, a2))
        }
        "saved_after_throw" => {
            let a0 = input.flag();
            let a1 = input.number();
            let a2 = input.number();
            both!(saved_after_throw(a0, a1, a2))
        }
        "s3_check" => {
            let a0 = input.flag();
            let a1 = input.flag();
            let a2 = input.flag();
            both!(s3_check(a0, a1, a2))
        }
        "consent_targets" => {
            let a0 = input.list(Input::text);
            let a1 = input.list(Input::text);
            let a2 = input.list(Input::flag);
            let a3 = input.list(Input::flag);
            let a4 = input.list(Input::text);
            both_vec!(consent_targets(&a0, &a1, &a2, &a3, &a4))
        }
        "propagate" => {
            let a0 = input.list(|r| r.number::<i64>());
            let a1 = input.list(|r| r.number::<i64>());
            let a2 = input.list(|r| r.number::<i64>());
            let a3 = input.list(|r| r.number::<i64>());
            let a4 = input.list(|r| r.number::<i64>());
            let a5 = input.list(|r| r.number::<i64>());
            let a6 = input.list(|r| r.number::<i64>());
            let a7 = input.list(Input::flag);
            both_vec!(propagate(&a0, &a1, &a2, &a3, &a4, &a5, &a6, &a7))
        }
        "undo_order" => {
            let a0 = input.list(|r| r.number::<i64>());
            let a1 = input.list(|r| r.number::<i64>());
            let a2 = input.list(|r| r.number::<i64>());
            let a3 = input.list(|r| r.number::<i64>());
            let a4 = input.list(|r| r.number::<i64>());
            let a5 = input.list(|r| r.number::<i64>());
            let a6 = input.list(Input::flag);
            both_vec!(undo_order(&a0, &a1, &a2, &a3, &a4, &a5, &a6))
        }
            name => panic!("unknown entry {name}"),
        };
        assert!(input.0.next().is_none());
        println!("{result}");
    }
}

fn sample(work: impl FnOnce()) -> (u128, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    work();
    (start.elapsed().as_nanos(), ALLOCS.load(Ordering::Relaxed) - before)
}

fn perf(name: &str, n: usize, rounds: usize, hand: impl Fn(), pruv: impl Fn()) {
    let mut timings = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    for round in 0..rounds {
        for offset in 0..2 {
            let lane = (round + offset) % 2;
            let measurement = if lane == 0 { sample(&hand) } else { sample(&pruv) };
            timings[lane].push(measurement);
        }
    }
    for (lane, samples) in ["hand", "pruv"].into_iter().zip(&mut timings) {
        samples.sort_unstable();
        let (ns, allocs) = samples[rounds / 2];
        println!("{name} {n} {lane} {ns} ns {allocs} alloc/realloc");
    }
}

fn performance(rounds: usize, large: usize, million: usize) {
    let seqs: Vec<i64> = (0..large as i64).rev().collect();
    let kinds = vec![0; large];
    let mut codes = vec![0; large];
    let pairs: Vec<i64> = seqs.chunks(2).flat_map(|pair| pair.iter().rev().copied()).collect();
    let ends: Vec<i64> = (1..=large as i64).collect();
    let empty_ends = vec![0; large];
    let flags = vec![true; large];
    if large > 0 { codes[large - 1] = 3; }
    macro_rules! lane {
        ($module:ident, propagate) => {
            || { black_box($module::propagate(black_box(&seqs), &kinds, &codes, &pairs, &ends, &[], &empty_ends, &flags)); }
        };
        ($module:ident, undo_order) => {
            || { black_box($module::undo_order(black_box(&seqs), &kinds, &pairs, &ends, &[], &empty_ends, &flags)); }
        };
        ($module:ident, judge_file) => {
            || {
                for i in 0..million {
                    black_box($module::judge_file(true, true, true, black_box(i % 2 == 0),
                        true, false, false, false, false, false));
                }
            }
        };
    }
    perf("propagate", large, rounds, lane!(hand, propagate), lane!(sol, propagate));
    perf("judge_file", million, rounds, lane!(hand, judge_file), lane!(sol, judge_file));
    perf("undo_order", large, rounds, lane!(hand, undo_order), lane!(sol, undo_order));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => performance(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        mode => panic!("unknown mode {mode}"),
    }
}
