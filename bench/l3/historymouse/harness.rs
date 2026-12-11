#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod port;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ENABLED: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn added(bytes: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if ENABLED.load(Relaxed) && !ptr.is_null() {
            added(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc_zeroed(layout);
        if ENABLED.load(Relaxed) && !ptr.is_null() {
            added(layout.size());
        }
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let replacement = System.realloc(ptr, layout, new_size);
        if ENABLED.load(Relaxed) && !replacement.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            added(new_size);
        }
        replacement
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ENABLED.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Input {
    button: i64,
    remote: bool,
    target: u8,
}

fn read_input(line: &str) -> Input {
    let mut fields = line.split_whitespace();
    Input {
        button: fields.next().unwrap().parse().unwrap(),
        remote: fields.next().unwrap() == "1",
        target: fields.next().unwrap().parse().unwrap(),
    }
}

macro_rules! calls {
    ($lane:ident, $call:ident) => {
        fn $call(input: &Input) -> (i64, bool, $lane::Target) {
            let target = match input.target {
                0 => $lane::Target::NonElement,
                1 => $lane::Target::MatchingElement,
                2 => $lane::Target::OtherElement,
                _ => panic!("invalid target observation"),
            };
            (input.button, input.remote, target)
        }
    };
}
calls!(hand, hand_input);
calls!(port, port_input);

macro_rules! decisions {
    ($lane:ident, $call:ident) => {
        fn $call(&(button, remote, target): &(i64, bool, $lane::Target)) -> u8 {
            match $lane::route(button, remote, target) {
                $lane::Route::Ignore => 0,
                $lane::Route::Back => 1,
                $lane::Route::Forward => 2,
            }
        }
    };
}
decisions!(hand, hand_call);
decisions!(port, port_call);

fn measure<T, R>(cases: &[T], call: impl Fn(&T) -> R) {
    let repetitions = 12_000_000 / cases.len();
    ENABLED.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..repetitions {
        for input in cases {
            black_box(call(black_box(input)));
        }
    }
    let elapsed = start.elapsed();
    ENABLED.store(false, Relaxed);
    let count = cases.len() * repetitions;
    assert_eq!(LIVE.load(Relaxed), 0);
    println!("{} {} {}", elapsed.as_nanos() as f64 / count as f64,
             ALLOCS.load(Relaxed), PEAK.load(Relaxed));
}

fn compare<T>(cases: &[T], call: impl Fn(&T) -> u8) {
    for case in cases {
        println!("{}", call(case));
    }
}

fn main() {
    let cases: Vec<Input> = io::stdin().lock().lines()
        .map(|line| read_input(&line.unwrap())).collect();
    match std::env::args().nth(1).as_deref() {
        Some("hand") => compare(&cases.iter().map(hand_input).collect::<Vec<_>>(), hand_call),
        Some("port") => compare(&cases.iter().map(port_input).collect::<Vec<_>>(), port_call),
        Some("time-hand") => measure(&cases.iter().map(hand_input).collect::<Vec<_>>(), |&(button, remote, target)| hand::route(button, remote, target)),
        Some("time-port") => measure(&cases.iter().map(port_input).collect::<Vec<_>>(), |&(button, remote, target)| port::route(button, remote, target)),
        _ => panic!("expected hand, port, time-hand or time-port"),
    }
}
