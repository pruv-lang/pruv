#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

const KINDS: &[&str] = &[@KINDS@];

fn classified(tag: &str) -> Option<bool> {
    match tag {
        "true" => Some(true),
        "false" => Some(false),
        "none" => None,
        tag => panic!("unknown classification {tag}"),
    }
}

// channel and kind travel as hex of UTF-8: they may hold tabs and newlines
fn unhex(text: &str) -> String {
    let bytes = (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn check_line(line: &str) -> (u64, u64) {
    let fields: Vec<_> = line.split('\t').collect();
    let &[op, channel, kind, raised, verdict, long] = fields.as_slice() else {
        panic!("invalid case packet");
    };
    let (channel, kind) = (unhex(channel), unhex(kind));
    let (channel, kind) = (channel.as_str(), kind.as_str());
    match op {
        "M" => {
            let raised = raised.parse().unwrap();
            let a = hand::channel_mutate(channel, kind, raised, classified(verdict));
            let b = sol::channel_mutate(channel, kind, raised, classified(verdict));
            (flags(a.mutate, a.long), flags(b.mutate, b.long))
        }
        "W" => {
            let long = long.parse().unwrap();
            (hand::first_wait_ms(channel, kind, long), sol::first_wait_ms(channel, kind, long))
        }
        "U" => (hand::unknown_ms(), sol::unknown_ms()),
        "P" => (hand::part_stall_ms(), sol::part_stall_ms()),
        _ => panic!("unknown case {op}"),
    }
}

fn flags(mutate: bool, long: bool) -> u64 {
    2 * u64::from(mutate) + u64::from(long)
}

fn display_flags(bits: u64) -> String {
    format!("{} {}", bits / 2, bits % 2)
}

struct Meter;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            ALLOCATIONS.fetch_add(1, Relaxed);
            grew(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        let pointer = unsafe { System.realloc(pointer, layout, bytes) };
        if !pointer.is_null() {
            ALLOCATIONS.fetch_add(1, Relaxed);
            LIVE.fetch_sub(layout.size(), Relaxed);
            grew(bytes);
        }
        pointer
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn measure(rounds: usize, mut operation: impl FnMut(usize) -> u64) {
    let mut times = Vec::with_capacity(rounds);
    let mut allocations = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
    let mut peak = 0;
    for _ in 0..rounds {
        let baseline = LIVE.load(Relaxed);
        PEAK.store(baseline, Relaxed);
        ALLOCATIONS.store(0, Relaxed);
        let start = Instant::now();
        for index in 0..1_000_000 {
            checksum = checksum.wrapping_add(black_box(operation(black_box(index))));
        }
        let elapsed = start.elapsed().as_nanos();
        allocations.push(ALLOCATIONS.load(Relaxed));
        peak = peak.max(PEAK.load(Relaxed) - baseline);
        times.push(elapsed);
    }
    times.sort_unstable();
    allocations.sort_unstable();
    println!("{} {} {checksum} {peak}", times[rounds / 2], allocations[rounds / 2]);
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    macro_rules! lane {
        ($module:ident) => {
            match cell {
                "channel_mutate" => measure(rounds, |i| {
                    let (channel, verdict) = match i % 8 {
                        0 => ("lair:attach-folder-files", Some(true)),
                        1 => ("remote:export-note", None),
                        2 => ("lair:read-example", None),
                        _ => ("lair:request", None),
                    };
                    let result = $module::channel_mutate(
                        black_box(channel), black_box(KINDS[i % KINDS.len()]),
                        black_box(i % 2 != 0), black_box(verdict),
                    );
                    flags(result.mutate, result.long)
                }),
                "first_wait_ms" => measure(rounds, |i| {
                    let channel = if i % 5 == 0 { "lair:save-draft" } else { "lair:request" };
                    $module::first_wait_ms(
                        black_box(channel), black_box(KINDS[i % KINDS.len()]), black_box(i % 2 != 0),
                    )
                }),
                "unknown_ms" => measure(rounds, |_| $module::unknown_ms()),
                "part_stall_ms" => measure(rounds, |_| $module::part_stall_ms()),
                _ => panic!("unknown smoke cell {cell}"),
            }
        };
    }
    match lane {
        "hand" => lane!(hand),
        "pruv" => lane!(sol),
        _ => panic!("unknown smoke lane {lane}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                let (a, b) = check_line(&line);
                if line.starts_with("M\t") {
                    println!("{}\t{}", display_flags(a), display_flags(b));
                } else {
                    println!("{a}\t{b}");
                }
            }
        }
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
