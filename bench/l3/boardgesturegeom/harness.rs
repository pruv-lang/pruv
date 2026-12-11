#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn float(words: &mut std::str::SplitWhitespace<'_>) -> f64 {
    f64::from_bits(u64::from_str_radix(words.next().unwrap(), 16).unwrap())
}

fn output<const N: usize>(values: [f64; N]) -> String {
    values.map(|v| format!("{:016x}", v.to_bits())).join(" ")
}

macro_rules! gesture {
    ($lane:ident, $vs:expr) => {{
        let [scroll_x, scroll_y, client_x, client_y, start_x, start_y,
             left, right, top, bottom, view_w, view_h] = $vs;
        $lane::Gesture { scroll_x, scroll_y, client_x, client_y, start_x, start_y,
                         left, right, top, bottom, view_w, view_h }
    }};
}

macro_rules! rect {
    ($lane:ident, $vs:expr) => {{
        let [x, y, w, h] = $vs;
        $lane::Rect { x, y, w, h }
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        match words.next().unwrap() {
            "drag" => {
                let left = float(&mut words);
                let top = float(&mut words);
                let values = std::array::from_fn(|_| float(&mut words));
                let a = hand::drag_delta(left, top, gesture!(hand, values));
                let b = sol::drag_delta(left, top, gesture!(sol, values));
                println!("{}\t{}", output([a.dx, a.dy]), output([b.dx, b.dy]));
            }
            "resize" => {
                let dir = words.next().unwrap();
                let values = std::array::from_fn(|_| float(&mut words));
                let dx = float(&mut words);
                let dy = float(&mut words);
                let ratio = float(&mut words);
                let a = hand::resized_rect(rect!(hand, values), dir, dx, dy, ratio);
                let b = sol::resized_rect(rect!(sol, values), dir, dx, dy, ratio);
                println!("{}\t{}", output([a.x, a.y, a.w, a.h]), output([b.x, b.y, b.w, b.h]));
            }
            _ => panic!("unknown input"),
        }
    }
}

macro_rules! sample {
    ($lane:ident, $cell:expr, $count:expr) => {
        match $cell {
            "drag" => {
                let f = black_box($lane::drag_delta as fn(f64, f64, $lane::Gesture) -> $lane::Delta);
                let group = gesture!($lane, [0.0, 10.0, 100.0, -100.0, 0.0, 0.0,
                                              10.0, 90.0, 8.0, 108.0, 100.0, 100.0]);
                for i in 0..$count {
                    black_box(f(black_box((i % 64) as f64), black_box(80.25), black_box(group)));
                }
            }
            "resize" => {
                let f = black_box($lane::resized_rect as fn($lane::Rect, &str, f64, f64, f64) -> $lane::Rect);
                let base = rect!($lane, [30.0, 40.0, 100.0, 80.0]);
                let dirs = ["nw", "ne", "sw", "se"];
                for i in 0..$count {
                    let dir = dirs[i % 4];
                    let ratio = if i % 2 == 0 { 1.25 } else { 0.0 };
                    black_box(f(black_box(base), black_box(dir), black_box(21.25),
                                black_box(-17.5), black_box(ratio)));
                }
            }
            _ => panic!("unknown cell"),
        }
    };
}

fn perf(lane: &str, cell: &str, count: usize) {
    let now = Instant::now();
    let before = memory::snapshot();
    if lane == "hand" {
        sample!(hand, cell, count);
    } else {
        sample!(sol, cell, count);
    }
    memory::report(now, before);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 1 {
        cases();
    } else {
        perf(&args[1], &args[2], args[3].parse().unwrap());
    }
}

// Count allocator calls and additional peak live bytes in the timed region.
mod memory {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::time::Instant;

    struct Counting;
    static ALLOCS: AtomicU64 = AtomicU64::new(0);
    static LIVE: AtomicU64 = AtomicU64::new(0);
    static PEAK: AtomicU64 = AtomicU64::new(0);

    fn grow(bytes: usize) {
        ALLOCS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(bytes as u64, Relaxed) + bytes as u64;
        PEAK.fetch_max(live, Relaxed);
    }

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let result = System.alloc(layout);
            if !result.is_null() {
                grow(layout.size());
            }
            result
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            LIVE.fetch_sub(layout.size() as u64, Relaxed);
            System.dealloc(ptr, layout);
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let result = System.realloc(ptr, layout, size);
            if !result.is_null() {
                LIVE.fetch_sub(layout.size() as u64, Relaxed);
                grow(size);
            }
            result
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    pub fn snapshot() -> (u64, u64) {
        let live = LIVE.load(Relaxed);
        PEAK.store(live, Relaxed);
        (ALLOCS.load(Relaxed), live)
    }

    pub fn report(start: Instant, (allocations, live): (u64, u64)) {
        println!(
            "{} {} {}",
            start.elapsed().as_nanos(),
            ALLOCS.load(Relaxed) - allocations,
            PEAK.load(Relaxed) - live,
        );
    }
}
