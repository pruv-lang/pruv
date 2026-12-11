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
static MEASURING: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if MEASURING.load(Relaxed) && !ptr.is_null() {
            ALLOCATIONS.fetch_add(1, Relaxed);
            PEAK.fetch_max(LIVE.fetch_add(layout.size(), Relaxed) + layout.size(), Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if MEASURING.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

enum Input {
    Down(usize, usize),
    Up(usize),
}

fn time<T: Copy>(inputs: &[T], step: impl Fn(T) -> usize) {
    let repetitions = 20_000_000 / inputs.len();
    assert!(repetitions > 0);
    MEASURING.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..repetitions {
        for &input in black_box(inputs) {
            black_box(step(input));
        }
    }
    let elapsed = start.elapsed();
    MEASURING.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0);
    println!(
        "{} {} {}",
        elapsed.as_nanos() as f64 / (repetitions * inputs.len()) as f64,
        ALLOCATIONS.load(Relaxed),
        PEAK.load(Relaxed)
    );
}

fn run(
    inputs: &[Input],
    down: impl Fn(usize, usize) -> usize,
    up: impl Fn(usize) -> usize,
    timing: bool,
) {
    if !timing {
        for input in inputs {
            let result = match *input {
                Input::Down(index, count) => down(index, count),
                Input::Up(index) => up(index),
            };
            println!("{result}");
        }
    } else if matches!(inputs.first(), Some(Input::Down(..))) {
        let prepared: Vec<_> = inputs.iter().map(|input| match *input {
            Input::Down(index, count) => (index, count),
            _ => panic!("mixed timing inputs"),
        }).collect();
        time(&prepared, |(index, count)| down(index, count));
    } else {
        let prepared: Vec<_> = inputs.iter().map(|input| match *input {
            Input::Up(index) => index,
            _ => panic!("mixed timing inputs"),
        }).collect();
        time(&prepared, up);
    }
}

fn main() {
    let inputs: Vec<_> = io::stdin().lock().lines()
        .map(|line| {
            let line = line.unwrap();
            let mut parts = line.split_whitespace();
            let entry = parts.next().unwrap();
            let index = parts.next().unwrap().parse().unwrap();
            match entry {
                "down" => Input::Down(index, parts.next().unwrap().parse().unwrap()),
                "up" => Input::Up(index),
                _ => panic!("unknown input entry"),
            }
        })
        .collect();
    match std::env::args().nth(1).as_deref() {
        Some("hand") => run(&inputs, hand::down, hand::up, false),
        Some("port") => run(&inputs, port::down, port::up, false),
        Some("time-hand") => run(&inputs, hand::down, hand::up, true),
        Some("time-port") => run(&inputs, port::down, port::up, true),
        _ => panic!("expected hand, port, time-hand, or time-port"),
    }
}
