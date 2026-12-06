#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

macro_rules! text_fact {
    ($module:ident, $kind:expr) => {
        match $kind {
            "absent" => $module::TextFact::Absent,
            "nonstring" => $module::TextFact::NotString,
            "string" => $module::TextFact::Str,
            _ => panic!("invalid text fact"),
        }
    };
}

macro_rules! rect {
    ($module:ident, $coords:expr) => {{
        let [left, top, width, height] = $coords;
        $module::Rect { left, top, width, height }
    }};
}

fn check_line(line: &str) -> (String, String) {
    let mut fields = line.split('\t');
    let result = match fields.next().unwrap() {
        "B" => (hand::bad_max().to_string(), sol::bad_max().to_string()),
        "C" => {
            let n = fields.next().unwrap().parse().unwrap();
            (bit(hand::steps_count_ok(n)), bit(sol::steps_count_ok(n)))
        }
        "S" => {
            let extra = fields.next().unwrap().parse().unwrap();
            let is_string = fields.next().unwrap().parse().unwrap();
            let kind = fields.next().unwrap();
            let len = fields.next().unwrap().parse().unwrap();
            let target = fields.next().unwrap();
            (
                format!("{:?}", hand::step_verdict(extra, is_string, target, text_fact!(hand, kind), len)),
                format!("{:?}", sol::step_verdict(extra, is_string, target, text_fact!(sol, kind), len)),
            )
        }
        op @ ("W" | "V") => {
            let mut number = || fields.next().unwrap().parse::<f64>().unwrap();
            let w = number();
            let h = number();
            let coords = std::array::from_fn(|_| number());
            let clip = if op == "V" && fields.next().unwrap() == "clip" {
                Some(std::array::from_fn(|_| fields.next().unwrap().parse().unwrap()))
            } else {
                None
            };
            let hand_rect = rect!(hand, coords);
            let hand = if op == "W" {
                hand::in_window(hand_rect, w, h)
            } else {
                hand::in_view(hand_rect, clip.map(|r| rect!(hand, r)), w, h)
            };
            #[cfg(pruv_geometry)]
            let pruv = {
                let sol_rect = rect!(sol, coords);
                bit(if op == "W" {
                    sol::in_window(sol_rect, w, h)
                } else {
                    sol::in_view(sol_rect, clip.map(|r| rect!(sol, r)), w, h)
                })
            };
            #[cfg(not(pruv_geometry))]
            let pruv = "-".to_owned();
            (bit(hand), pruv)
        }
        op => panic!("unknown case {op}"),
    };
    assert!(fields.next().is_none());
    result
}

fn bit(value: bool) -> String {
    u8::from(value).to_string()
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, bytes) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> usize) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0usize;
    for _ in 0..rounds {
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for i in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(black_box(i))));
        }
        let ns = start.elapsed().as_nanos();
        let allocations = ALLOCS.load(Relaxed);
        samples.push((ns, allocations));
    }
    samples.sort_unstable();
    let (ns, allocations) = samples[rounds / 2];
    println!("{ns} {allocations} {checksum}");
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    macro_rules! step {
        ($module:ident) => {
            measure(rounds, 1_000_000, |i| {
                let (target, text, len) = black_box([
                    ("settings", $module::TextFact::Str, 0),
                    ("settings.workspace", $module::TextFact::Str, 160),
                    ("settings.remote", $module::TextFact::Str, 161),
                    ("__proto__", $module::TextFact::Str, 1),
                    ("send", $module::TextFact::Absent, 0),
                    ("board", $module::TextFact::NotString, 0),
                    ("sidebar", $module::TextFact::Str, 1),
                    ("notepad", $module::TextFact::Str, 3),
                ][i % 8]);
                match $module::step_verdict(i % 11 == 0, i % 13 != 0, target, text, len) {
                    $module::StepVerdict::WithText => 1,
                    $module::StepVerdict::WithoutText => 2,
                    $module::StepVerdict::Bad => 3,
                    $module::StepVerdict::UnknownTarget => 4,
                }
            })
        };
    }
    macro_rules! view {
        ($module:ident) => {
            measure(rounds, 1_000_000, |i| {
                let coords = black_box([(i % 128) as f64 - 12.5, 3.0, 8.0, 6.0]);
                let clip = black_box((i % 3 != 0).then(|| rect!($module, [10.0, 4.0, 50.0, 30.0])));
                usize::from($module::in_view(rect!($module, coords), clip, 100.0, 64.0))
            })
        };
    }
    match (cell, lane) {
        ("step_verdict", "hand") => step!(hand),
        ("step_verdict", "pruv") => step!(sol),
        ("in_view", "hand") => view!(hand),
        #[cfg(pruv_geometry)]
        ("in_view", "pruv") => view!(sol),
        ("steps_count_ok", "hand") => {
            measure(rounds, 1_000_000, |i| usize::from(hand::steps_count_ok(i % 8)))
        }
        ("steps_count_ok", "pruv") => {
            measure(rounds, 1_000_000, |i| usize::from(sol::steps_count_ok(i % 8)))
        }
        _ => panic!("unknown perf cell/lane {cell}/{lane}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let (hand, pruv) = check_line(&line.unwrap());
                println!("{hand}\t{pruv}");
            }
        }
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
