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

macro_rules! dimensions {
    ($lane:ident, $values:expr) => {{
        let [nat_w, nat_h, stage_w, stage_h] = $values;
        $lane::Dimensions { nat_w, nat_h, stage_w, stage_h }
    }};
}

macro_rules! initial {
    ($lane:ident) => {
        $lane::Transform { min: 1.0, scale: 1.0, x: 0.0, y: 0.0, touched: false }
    };
}

macro_rules! step {
    ($lane:ident, $state:ident, $total:ident, $dims:expr, $action:expr, $words:expr) => {{
        let d = dimensions!($lane, $dims);
        let o = if $action == "fit" {
            $lane::fit(d, $state)
        } else {
            let mut w = $words.clone();
            $lane::zoom_at(d, $state, float(&mut w), float(&mut w), float(&mut w))
        };
        $state = $lane::Transform { min: o.min, scale: o.scale, x: o.x, y: o.y, touched: o.touched };
        $total += usize::from(o.scheduled);
        format!("{:016x} {:016x} {:016x} {:016x} {} {}",
                o.min.to_bits(), o.scale.to_bits(), o.x.to_bits(), o.y.to_bits(),
                u8::from(o.touched), $total)
    }};
}

fn cases() {
    let mut hand_state = initial!(hand);
    let mut sol_state = initial!(sol);
    let mut hand_schedules = 0;
    let mut sol_schedules = 0;
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let action = words.next().unwrap();
        if words.next() == Some("1") {
            hand_state = initial!(hand);
            sol_state = initial!(sol);
            hand_schedules = 0;
            sol_schedules = 0;
        }
        let dims: [f64; 4] = std::array::from_fn(|_| float(&mut words));
        let hand = step!(hand, hand_state, hand_schedules, dims, action, words);
        let sol = step!(sol, sol_state, sol_schedules, dims, action, words);
        println!("{hand}\t{sol}");
    }
}

macro_rules! sample {
    ($lane:ident, $cell:expr, $count:expr) => {{
        let fit = black_box($lane::fit as fn($lane::Dimensions, $lane::Transform) -> $lane::Outcome);
        let zoom = black_box($lane::zoom_at as fn($lane::Dimensions, $lane::Transform, f64, f64, f64) -> $lane::Outcome);
        let mut state = initial!($lane);
        for i in 0..$count {
            let offset = (i % 128) as f64;
            let dims = dimensions!($lane, [400.0 + offset, 350.0, 200.0, 220.0]);
            let result = if $cell == "fit" {
                fit(black_box(dims), black_box(state))
            } else {
                let target = if i % 2 == 0 { 2.0 } else { 1.0 };
                zoom(black_box(dims), black_box(state), black_box(target), black_box(offset), black_box(60.0))
            };
            let result = black_box(result);
            state = $lane::Transform {
                min: result.min, scale: result.scale, x: result.x, y: result.y, touched: result.touched,
            };
        }
    }};
}

fn perf(lane: &str, cell: &str, count: usize) {
    let before = memory::snapshot();
    let now = Instant::now();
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
