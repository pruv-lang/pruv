#![allow(dead_code, unused_parens)]

#[path = "hand/composerbounds.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::io::{self, BufRead};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static TRACK: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn grow(bytes: usize) {
    ALLOCATIONS.fetch_add(1, Relaxed);
    let total = LIVE.fetch_add(bytes as u64, Relaxed) + bytes as u64;
    PEAK.fetch_max(total, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() && TRACK.load(Relaxed) {
            grow(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if TRACK.load(Relaxed) {
            LIVE.fetch_sub(layout.size() as u64, Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        if !ptr.is_null() && TRACK.load(Relaxed) {
            LIVE.fetch_sub(layout.size() as u64, Relaxed);
            grow(size);
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn sample(iterations: u64, mut evaluate: impl FnMut() -> u64) {
    let mut checksum = 0u64;
    let start = Instant::now();
    for _ in 0..iterations {
        checksum = checksum.wrapping_add(evaluate());
    }
    let elapsed = start.elapsed();
    TRACK.store(true, Relaxed);
    assert_eq!(black_box(evaluate()).wrapping_mul(iterations), checksum);
    TRACK.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0);
    // Linux wait4 can include the parent's high-water mark before exec.
    let rss = std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|status| status.lines().find_map(|line| {
            line.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse::<u64>().ok()
        }))
        .unwrap_or(0) * 1024;
    println!("{:.4} {} {} {} {}", elapsed.as_nanos() as f64 / iterations as f64,
             ALLOCATIONS.load(Relaxed), PEAK.load(Relaxed), rss, checksum);
}

#[derive(Clone, Copy)]
struct HostReads {
    has_prompt: bool,
    has_main: bool,
    min: f64,
    main_height: f64,
    main_bottom: f64,
    textarea_height: f64,
    has_area: bool,
    area_top: f64,
    area_bottom: f64,
    margin: f64,
    has_view: bool,
    view_top: f64,
    view_height: f64,
}

fn parse_reads(fields: &mut std::str::SplitWhitespace<'_>) -> HostReads {
    let mut next = || fields.next().unwrap().parse::<f64>().unwrap();
    HostReads {
        has_prompt: next() != 0.0,
        has_main: next() != 0.0,
        min: next(),
        main_height: next(),
        main_bottom: next(),
        textarea_height: next(),
        has_area: next() != 0.0,
        area_top: next(),
        area_bottom: next(),
        margin: next(),
        has_view: next() != 0.0,
        view_top: next(),
        view_height: next(),
    }
}

macro_rules! layout {
    ($port:ident, $reads:ident) => {
        $port::Layout {
            has_prompt: $reads.has_prompt,
            has_main: $reads.has_main,
            min: $reads.min,
            main_height: $reads.main_height,
            main_bottom: $reads.main_bottom,
            textarea_height: $reads.textarea_height,
            has_area: $reads.has_area,
            area_top: $reads.area_top,
            area_bottom: $reads.area_bottom,
            margin: $reads.margin,
            has_view: $reads.has_view,
            view_top: $reads.view_top,
            view_height: $reads.view_height,
        }
    };
}

macro_rules! evaluate {
    ($port:ident, $line:ident) => {{
        let mut fields = $line.split_whitespace();
        if $line.starts_with("drag ") {
            fields.next();
            let mut next = || fields.next().unwrap().parse::<f64>().unwrap();
            let request = next();
            let bounds = $port::Bounds { min: next(), max: next() };
            println!("{:016x}", $port::clamp_to(request, bounds).to_bits());
        } else {
            let reads = parse_reads(&mut fields);
            let request = fields.next().unwrap().parse().unwrap();
            let result = $port::judge_bounds(layout!($port, reads), request);
            if result.present {
                println!("{:016x} {:016x} {:016x}",
                         result.min.to_bits(), result.max.to_bits(), result.height.to_bits());
            } else {
                println!("none");
            }
        }
        assert!(fields.next().is_none());
    }};
}

macro_rules! perf {
    ($port:ident, $cell:ident, $iterations:ident) => {{
        if $cell == "drag-round" {
            let bounds = $port::Bounds { min: 32.0, max: 139.0 };
            sample($iterations, || {
                black_box($port::clamp_to(black_box(90.5), black_box(bounds))).to_bits()
            });
        } else {
            let reads = HostReads {
                has_prompt: $cell != "missing-prompt",
                has_main: true,
                min: 32.0,
                main_height: 480.0,
                main_bottom: 480.0,
                textarea_height: 100.0,
                has_area: $cell != "missing-area",
                area_top: 100.0,
                area_bottom: 500.0,
                margin: 0.5,
                has_view: true,
                view_top: if $cell == "same-top" { 100.0 } else { 99.0 },
                view_height: 260.0,
            };
            let layout = layout!($port, reads);
            sample($iterations, || {
                let result = black_box($port::judge_bounds(black_box(layout), black_box(90.5)));
                result.min.to_bits() ^ result.max.to_bits() ^ result.height.to_bits() ^ u64::from(result.present)
            });
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let lane = &args[1];
    if let Some(cell) = args.get(2) {
        let iterations = args[3].parse().unwrap();
        match lane.as_str() {
            "hand" => perf!(hand, cell, iterations),
            #[cfg(not(hand_only))]
            "pruv" => perf!(solution, cell, iterations),
            _ => panic!("unknown lane {lane}"),
        }
    } else {
        for line in io::stdin().lock().lines() {
            let line = line.unwrap();
            match lane.as_str() {
                "hand" => evaluate!(hand, line),
                #[cfg(not(hand_only))]
                "pruv" => evaluate!(solution, line),
                _ => panic!("unknown lane {lane}"),
            }
        }
    }
}
