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

#[derive(Default)]
struct Input {
    has_scene: Vec<i64>,
    keys: Vec<String>,
    ms: Vec<i64>,
    duration: Vec<i64>,
    pending: i64,
}

fn decode_key(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn parse(line: &str) -> Input {
    let mut words = line.split_whitespace();
    let mut input = Input { pending: words.next().unwrap().parse().unwrap(), ..Input::default() };
    while let Some(has_scene) = words.next() {
        input.has_scene.push(has_scene.parse().unwrap());
        input.keys.push(decode_key(words.next().unwrap()));
        input.ms.push(words.next().unwrap().parse().unwrap());
        input.duration.push(words.next().unwrap().parse().unwrap());
    }
    input
}

fn wire(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let input = parse(&line.unwrap());
        let hand = hand::group_attachments(&input.has_scene, &input.keys, &input.ms, &input.duration, input.pending);
        #[cfg(hand_only)]
        println!("{}", wire(hand.as_slice()));
        #[cfg(not(hand_only))]
        {
            let pruv = pruv::group_attachments(&input.has_scene, &input.keys, &input.ms, &input.duration, input.pending);
            println!("{}|{}", wire(hand.as_slice()), wire(pruv.as_slice()));
        }
    }
}

fn perf_input(n: usize, clips: usize) -> Input {
    let mut input = Input { pending: (n * 3 / 4) as i64, ..Input::default() };
    for i in 0..n {
        input.has_scene.push(i64::from(i % 7 != 0));
        input.keys.push(format!("clip-{}", i % clips));
        input.ms.push(((i * 37) % 11 * 250) as i64);
        input.duration.push(6_000 + i as i64);
    }
    input
}

fn measure<T>(reps: usize, mut run: impl FnMut() -> T) -> (u128, u64) {
    let allocs_before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..reps {
        black_box(run());
    }
    (start.elapsed().as_nanos(), ALLOCS.load(Ordering::Relaxed) - allocs_before)
}

#[cfg(not(hand_only))]
fn perf(rounds: usize, reps: usize) {
    for (cell, n, clips) in [("M", 16, 3), ("L", 200, 12)] {
        let input = perf_input(n, clips);
        let hand = |x: &Input| hand::group_attachments(&x.has_scene, &x.keys, &x.ms, &x.duration, x.pending);
        let pruv = |x: &Input| pruv::group_attachments(&x.has_scene, &x.keys, &x.ms, &x.duration, x.pending);
        assert_eq!(hand(&input).as_slice(), pruv(&input).as_slice());
        for round in 0..rounds {
            let (h, p);
            if round % 2 == 0 {
                h = measure(reps, || hand(black_box(&input)));
                p = measure(reps, || pruv(black_box(&input)));
            } else {
                p = measure(reps, || pruv(black_box(&input)));
                h = measure(reps, || hand(black_box(&input)));
            }
            for (lane, (ns, allocs)) in [("hand", h), ("pruv", p)] {
                println!("{cell} {lane} {ns} {allocs}");
            }
        }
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
