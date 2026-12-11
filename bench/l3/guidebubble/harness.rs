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

macro_rules! measurements {
    ($lane:ident, $values:expr) => {{
        let [vw, vh, left, top, right, bottom, bw, bh] = $values;
        (
            $lane::Size { width: vw, height: vh },
            $lane::Rect { left, top, right, bottom },
            $lane::Size { width: bw, height: bh },
        )
    }};
}

macro_rules! inspect {
    ($lane:ident, $values:expr) => {{
        let (viewport, target, bubble) = measurements!($lane, $values);
        let spot = $lane::bubble_spot(viewport, target, bubble);
        let (left, top) = (spot.left.to_bits(), spot.top.to_bits());
        let css = $lane::css_pixels(spot);
        format!("{left:016x} {top:016x} {}px {}px", css.left, css.top)
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        assert_eq!(words.next(), Some("spot"));
        let measurements: [f64; 8] = std::array::from_fn(|_| float(&mut words));
        println!("{}\t{}", inspect!(hand, measurements), inspect!(sol, measurements));
    }
}

macro_rules! sample {
    ($lane:ident, $inputs:expr, $count:expr) => {{
        let place = black_box($lane::bubble_spot as fn($lane::Size, $lane::Rect, $lane::Size) -> $lane::Spot);
        let css_pixels = black_box($lane::css_pixels as fn($lane::Spot) -> $lane::Spot);
        let (viewport, mut target, bubble) = measurements!($lane, $inputs);
        let left = target.left;
        for i in 0..$count {
            target.left = left + (i % 8) as f64 / 16.0;
            let spot = place(black_box(viewport), black_box(target), black_box(bubble));
            black_box(css_pixels(spot));
        }
    }};
}

fn perf(lane: &str, cell: &str, count: usize) {
    let inputs = match cell {
        "below" => [100.0, 100.0, 40.25, 40.0, 60.0, 60.5, 20.0, 20.0],
        "above" => [100.0, 100.0, 40.25, 70.5, 60.0, 90.0, 20.0, 20.0],
        "right" => [100.0, 100.0, 5.0, 10.5, 15.25, 90.0, 55.0, 50.0],
        "left" => [100.0, 100.0, 80.25, 10.5, 90.0, 90.0, 55.0, 50.0],
        "fallback" => [100.0, 100.0, 40.25, 40.0, 60.0, 60.0, 65.0, 75.0],
        _ => panic!("unknown cell"),
    };
    let before = memory::snapshot();
    let now = Instant::now();
    if lane == "hand" {
        sample!(hand, inputs, count);
    } else {
        sample!(sol, inputs, count);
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
