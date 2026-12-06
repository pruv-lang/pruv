#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod port;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(size: usize) {
    CALLS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            allocated(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let updated = System.realloc(ptr, layout, size);
        if !updated.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            allocated(size);
        }
        updated
    }
}

#[global_allocator]
static ALLOC: Meter = Meter;

fn decode(token: &str) -> String {
    assert!(token.starts_with('x'));
    let hex = &token[1..];
    assert_eq!(hex.len() % 2, 0);
    String::from_utf8(
        (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect(),
    ).unwrap()
}

fn encode(text: &str) -> String {
    use std::fmt::Write;
    let mut token = String::from("x");
    for byte in text.bytes() {
        write!(token, "{byte:02x}").unwrap();
    }
    token
}

fn cases() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        match fields.next().unwrap() {
            "path" => {
                let path = decode(fields.next().unwrap());
                writeln!(out, "{}|{}", encode(hand::last_segment(&path)), encode(port::last_segment(&path))).unwrap();
            }
            "refusal" => {
                let key = decode(fields.next().unwrap());
                let dir = decode(fields.next().unwrap());
                let format = |matched: bool, segment: fn(&str) -> &str| {
                    if matched { encode(segment(&dir)) } else { String::from("-") }
                };
                writeln!(out, "{}|{}",
                    format(hand::other_worktree_hidden(&key, &dir), hand::last_segment),
                    format(port::other_worktree_hidden(&key, &dir), port::last_segment),
                ).unwrap();
            }
            other => panic!("unknown case {other}"),
        }
        assert!(fields.next().is_none());
    }
}

fn measure(work: impl FnOnce()) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    CALLS.store(0, Relaxed);
    let start = Instant::now();
    work();
    let elapsed = start.elapsed().as_nanos();
    let calls = CALLS.load(Relaxed);
    let peak = PEAK.load(Relaxed) - baseline;
    println!("{elapsed} {calls} {peak}");
}

fn perf(lane: &str, cell: &str) {
    match cell {
        "last_segment" => {
            let path = format!("/{}", "x".repeat(1048575));
            if lane == "hand" {
                measure(|| for _ in 0..100 {
                    black_box(hand::last_segment(black_box(&path)));
                });
            } else {
                measure(|| for _ in 0..100 {
                    black_box(port::last_segment(black_box(&path)));
                });
            }
        }
        "other_worktree_hidden" => {
            let key = "wireRequests.service.branchInOtherWorktree";
            let dir = "/work/leaf";
            if lane == "hand" {
                measure(|| for _ in 0..2_000_000 {
                    black_box(hand::other_worktree_hidden(black_box(key), black_box(dir)));
                });
            } else {
                measure(|| for _ in 0..2_000_000 {
                    black_box(port::other_worktree_hidden(black_box(key), black_box(dir)));
                });
            }
        }
        _ => panic!("unknown cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_] => cases(),
        [_, mode, lane, cell] if mode == "perf" => perf(lane, cell),
        _ => panic!("expected perf <hand|pruv> <cell>"),
    }
}
