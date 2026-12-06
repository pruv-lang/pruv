#![allow(dead_code, unused_imports)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        System.dealloc(p, layout)
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(p, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn wire(values: impl IntoIterator<Item = impl ToString>) -> String {
    values.into_iter().map(|value| value.to_string()).collect::<Vec<_>>().join(",")
}

fn run(line: &str) -> String {
    let mut words = line.split_whitespace();
    let kind = words.next().unwrap();
    let args: Vec<i64> = words.map(|word| word.parse().unwrap()).collect();
    macro_rules! both {
        ($call:ident($($arg:expr),*)) => {{
            let hand = hand::$call($($arg),*).to_string();
            #[cfg(not(hand_only))]
            return format!("{}|{}", hand, pruv::$call($($arg),*));
            #[cfg(hand_only)]
            return hand;
        }};
    }
    match kind {
        "V" => both!(valid_meta(args[0], args[1], args[2], args[3], args[4], args[5], args[6],
            args[7], args[8], args[9], args[10], args[11], args[12], args[13], args[14], args[15])),
        "S" => both!(sweep_code(args[0], args[1], args[2])),
        "K" => both!(list_keep(args[0], args[1], args[2], args[3])),
        "E" => both!(expires_at(args[0], args[1])),
        "N" => both!(stale_name(args[0], args[1], args[2])),
        "O" => {
            let n = usize::try_from(args[0]).unwrap();
            let (created, ranks) = args[1..].split_at(n);
            assert_eq!(ranks.len(), n);
            let hand = wire(hand::list_order(created, ranks));
            #[cfg(not(hand_only))]
            return format!("{}|{}", hand, wire(pruv::list_order(created, ranks).as_slice()));
            #[cfg(hand_only)]
            return hand;
        }
        _ => panic!("bad case kind {kind}"),
    }
}

fn cases() {
    for line in io::stdin().lock().lines() {
        println!("{}", run(&line.unwrap()));
    }
}

fn measure<T>(reps: usize, mut f: impl FnMut() -> T) -> (u128, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..reps {
        black_box(f());
    }
    (start.elapsed().as_nanos(), ALLOCS.load(Ordering::Relaxed) - before)
}

#[cfg(not(hand_only))]
fn perf(rounds: usize, reps: usize) {
    let mut state = 1u32;
    let mut random = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        i64::from(state >> 8)
    };
    let created: Vec<_> = (0..20_000).map(|_| random() % 4000).collect();
    let ranks: Vec<_> = (0..created.len()).map(|_| random()).collect();
    assert!(hand::list_order(&created, &ranks).into_iter().map(|i| i as i64)
        .eq(pruv::list_order(&created, &ranks).as_slice().iter().copied()));
    let tiny = reps * 10_000;
    for round in 0..rounds {
        macro_rules! cell {
            ($name:literal, $reps:expr, $hand:expr, $pruv:expr) => {{
                let (h, p);
                if round % 2 == 0 {
                    h = measure($reps, || $hand);
                    p = measure($reps, || $pruv);
                } else {
                    p = measure($reps, || $pruv);
                    h = measure($reps, || $hand);
                }
                for (lane, (ns, allocs)) in [("hand", h), ("pruv", p)] {
                    println!("{} {lane} {} {}", $name, ns as f64 / $reps as f64,
                        allocs as f64 / $reps as f64);
                }
            }};
        }
        cell!("list_order_L", reps, hand::list_order(black_box(&created), black_box(&ranks)),
            pruv::list_order(black_box(&created), black_box(&ranks)));
        cell!("sweep_code_tiny", tiny, hand::sweep_code(black_box(1), black_box(0), black_box(1)),
            pruv::sweep_code(black_box(1), black_box(0), black_box(1)));
        cell!("expires_at_tiny", tiny, hand::expires_at(black_box(12), black_box(7)),
            pruv::expires_at(black_box(12), black_box(7)));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases | perf <rounds> <reps>"),
    }
}
