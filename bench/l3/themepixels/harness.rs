#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn input(line: &str) -> (bool, usize, usize, Vec<u8>) {
    let mut parts = line.split_whitespace();
    let undo = parts.next().unwrap() == "1";
    let offset = parts.next().unwrap().parse().unwrap();
    let size = parts.next().unwrap().parse().unwrap();
    let hex = parts.next().unwrap();
    let backing = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    (undo, offset, size, backing)
}

fn output(range: (u8, u8), transparent: bool, backing: &[u8]) -> String {
    use std::fmt::Write;
    let mut text = format!("{} {} {} ", range.0, range.1, u8::from(transparent));
    for byte in backing {
        write!(&mut text, "{byte:02x}").unwrap();
    }
    text
}

macro_rules! result {
    ($lane:ident, $backing:expr, $offset:expr, $size:expr, $undo:expr) => {{
        let view = &mut $backing[$offset..$offset + $size];
        let range = $lane::channel_range(view);
        let transparent = $lane::has_transparency(view);
        $lane::premultiply(view, $undo);
        output(range, transparent, &$backing)
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let (undo, offset, size, backing) = input(&line.unwrap());
        let mut hand = backing.clone();
        let mut port = backing;
        println!("{}\t{}", result!(hand, hand, offset, size, undo),
                 result!(sol, port, offset, size, undo));
    }
}

macro_rules! sample {
    ($lane:ident, $cell:expr, $view:expr, $count:expr) => {
        match $cell {
            "range" => {
                let f = black_box($lane::channel_range as fn(&[u8]) -> (u8, u8));
                for _ in 0..$count {
                    black_box(f(black_box($view)));
                }
            }
            "transparency" => {
                let f = black_box($lane::has_transparency as fn(&[u8]) -> bool);
                for _ in 0..$count {
                    black_box(f(black_box($view)));
                }
            }
            "forward" | "undo" => {
                let f = black_box($lane::premultiply as fn(&mut [u8], bool));
                let undo = $cell == "undo";
                for _ in 0..$count {
                    f(black_box(&mut *$view), black_box(undo));
                }
            }
            _ => panic!("unknown cell"),
        }
    };
}

fn perf(lane: &str, cell: &str, count: usize) {
    let mut backing = vec![255u8; 4096 * 4 + 2];
    let view = &mut backing[1..1 + 4096 * 4];
    for (index, pixel) in view.chunks_exact_mut(4).enumerate() {
        pixel[..3].copy_from_slice(&[index as u8, 99, 47]);
        pixel[3] = if cell == "forward" || cell == "undo" {
            match index % 4 {
                0 => 0,
                1 => 2,
                2 => 128,
                _ => 255,
            }
        } else {
            255
        };
    }
    let now = Instant::now();
    let before = memory::snapshot();
    if lane == "hand" {
        sample!(hand, cell, view, count);
    } else {
        sample!(sol, cell, view, count);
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
