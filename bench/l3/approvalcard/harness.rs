#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

macro_rules! status {
    ($m:ident, $value:expr) => {
        match $value {
            "pending" => $m::ApprovalStatus::Pending,
            "accepted" => $m::ApprovalStatus::Accepted,
            "declined" => $m::ApprovalStatus::Declined,
            "expired" => $m::ApprovalStatus::Expired,
            _ => panic!("unknown approval status"),
        }
    };
}

macro_rules! scope {
    ($m:ident, $value:expr) => {
        match $value {
            "once" => $m::Scope::Once,
            "project" => $m::Scope::Project,
            "project-all" => $m::Scope::ProjectAll,
            _ => panic!("unknown scope"),
        }
    };
}

macro_rules! remember {
    ($m:ident, $value:expr) => {
        match $value {
            "absent" => $m::RememberFlag::Absent,
            "true" => $m::RememberFlag::True,
            "false" => $m::RememberFlag::False,
            "other" => $m::RememberFlag::Other,
            _ => panic!("unknown remember flag"),
        }
    };
}

macro_rules! formatted_size {
    ($m:ident, $size:expr) => {{
        // Unit by variant index: the rs/llvm result is the entry record sol::pruv_elements::Size with its own Unit copy.
        let size = $size;
        let value = size.value;
        match size.unit as usize {
            0 => format!("{value}B"),
            1 => format!("{value}KB"),
            2 => format!("{}.{}MB", value / 10, value % 10),
            3 => format!("{}.{}GB", value / 10, value % 10),
            unit => panic!("invalid unit {unit}"),
        }
    }};
}

macro_rules! rectangle {
    ($m:ident, $coords:expr) => {{
        let [x, y, width, height] = $coords;
        $m::Rect { x, y, width, height }
    }};
}

macro_rules! clamp_bits {
    ($m:ident, $coords:expr) => {{
        let $m::Rect { x, y, width, height } = $m::clamp_rect(rectangle!($m, $coords));
        [x, y, width, height].map(|value| format!("{:016x}", value.to_bits())).join(",")
    }};
}

fn check_line(line: &str) -> (String, String) {
    let mut fields = line.split('\t');
    let result = match fields.next().unwrap() {
        "H" => {
            let state = fields.next().unwrap();
            let agent: bool = fields.next().unwrap().parse().unwrap();
            (
                format!("{:?}", hand::handoff_status(status!(hand, state), agent)),
                format!("{:?}", sol::handoff_status(status!(sol, state), agent)),
            )
        }
        "S" => {
            let value = fields.next().unwrap();
            (
                format!("{:?}", hand::action_scope_label(scope!(hand, value))),
                format!("{:?}", sol::action_scope_label(scope!(sol, value))),
            )
        }
        "R" => {
            let value = fields.next().unwrap();
            (
                u8::from(hand::remember_of(remember!(hand, value))).to_string(),
                u8::from(sol::remember_of(remember!(sol, value))).to_string(),
            )
        }
        "F" => {
            let [code, empty, section] =
                std::array::from_fn(|_| fields.next().unwrap().parse::<bool>().unwrap());
            (
                format!("{:?}", hand::fill_summary(code, empty, section)),
                format!("{:?}", sol::fill_summary(code, empty, section)),
            )
        }
        "B" => {
            let bytes = fields.next().unwrap().parse().unwrap();
            (
                formatted_size!(hand, hand::approval_file_size(bytes)),
                formatted_size!(sol, sol::approval_file_size(bytes)),
            )
        }
        "C" => {
            let coords = std::array::from_fn(|_| fields.next().unwrap().parse::<f64>().unwrap());
            #[cfg(pruv_geometry)]
            let pruv = clamp_bits!(sol, coords);
            #[cfg(not(pruv_geometry))]
            let pruv = "-".to_owned();
            (clamp_bits!(hand, coords), pruv)
        }
        op => panic!("unknown case {op}"),
    };
    assert!(fields.next().is_none());
    result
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

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> u64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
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
    macro_rules! size {
        ($m:ident) => {
            measure(rounds, 1_000_000, |i| {
                let bytes = black_box(match i % 4 {
                    0 => i as u64 % 1024,
                    1 => 1024 + i as u64,
                    2 => 1048576 + i as u64 * 601,
                    _ => 1073741824 + i as u64 * 100007,
                });
                let value = $m::approval_file_size(bytes);
                value.value ^ (value.unit as u64)
            })
        };
    }
    macro_rules! clamp {
        ($m:ident) => {
            measure(rounds, 1_000_000, |i| {
                let coords = black_box([(i % 128) as f64 / 64.0 - 0.25, 0.75, 0.9, 0.6]);
                let out = $m::clamp_rect(rectangle!($m, coords));
                out.x.to_bits() ^ out.y.to_bits() ^ out.width.to_bits() ^ out.height.to_bits()
            })
        };
    }
    macro_rules! remember_cell {
        ($m:ident) => {
            measure(rounds, 1_000_000, |i| {
                let flag = [$m::RememberFlag::Absent, $m::RememberFlag::True,
                            $m::RememberFlag::False, $m::RememberFlag::Other][i % 4];
                u64::from($m::remember_of(black_box(flag)))
            })
        };
    }
    macro_rules! fill {
        ($m:ident) => {
            measure(rounds, 1_000_000, |i| {
                let (code, empty, section) = black_box((i & 1 != 0, i & 2 != 0, i & 4 != 0));
                $m::fill_summary(code, empty, section) as u64
            })
        };
    }
    match (cell, lane) {
        ("file_size", "hand") => size!(hand),
        ("file_size", "pruv") => size!(sol),
        ("clamp_rect", "hand") => clamp!(hand),
        #[cfg(pruv_geometry)]
        ("clamp_rect", "pruv") => clamp!(sol),
        ("remember_of", "hand") => remember_cell!(hand),
        ("remember_of", "pruv") => remember_cell!(sol),
        ("fill_summary", "hand") => fill!(hand),
        ("fill_summary", "pruv") => fill!(sol),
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
