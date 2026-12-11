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

fn text(hex: &str) -> String {
    let bytes = (0..hex.len()).step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

struct Input {
    has_tab: bool,
    lock: String,
    has_owner: bool,
    owner: String,
    takeover: u8,
}

fn read_input(line: &str) -> Input {
    let mut fields = line.split('\t');
    let has_tab = fields.next().unwrap() == "1";
    let lock = text(fields.next().unwrap());
    let has_owner = fields.next().unwrap() == "1";
    let owner = text(fields.next().unwrap());
    let takeover = fields.next().unwrap().parse().unwrap();
    assert!(fields.next().is_none());
    Input { has_tab, lock, has_owner, owner, takeover }
}

fn hand_call(input: &Input) -> u8 {
    hand::address_submit_mode(input.has_tab, &input.lock, input.has_owner, &input.owner, input.takeover)
}

fn port_call(input: &Input) -> u8 {
    port::address_submit_mode(input.has_tab, &input.lock, input.has_owner, &input.owner, input.takeover)
}

fn compare(cases: &[Input], call: fn(&Input) -> u8) {
    for input in cases {
        let route = match call(input) {
            0 => "null",
            1 => "move",
            2 => "open",
            tag => panic!("unknown address route {tag}"),
        };
        println!("{route}");
    }
}

fn measure(cases: &[Input], call: impl Fn(&Input) -> u8) {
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

fn main() {
    let cases: Vec<Input> = io::stdin().lock().lines()
        .map(|line| read_input(&line.unwrap())).collect();
    match std::env::args().nth(1).as_deref() {
        Some("hand") => compare(&cases, hand_call),
        Some("port") => compare(&cases, port_call),
        Some("time-hand") => measure(&cases, hand_call),
        Some("time-port") => measure(&cases, port_call),
        _ => panic!("expected hand, port, time-hand or time-port"),
    }
}
