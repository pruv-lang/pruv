#![allow(dead_code, unused_imports)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::BufRead;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(ptr: *mut u8, old: usize, new: usize) {
    if !ptr.is_null() {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(old, Relaxed);
        let previous = LIVE.fetch_add(new, Relaxed);
        PEAK.fetch_max(previous + new, Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        allocated(ptr, layout.size(), size);
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

// Neutral rows; each lane builds its own types from them.
type ActRow = (usize, String);
type ApprRow = (String, bool, usize);

macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::$m as m;
            use super::{ActRow, ApprRow};
            pub fn kind(k: usize) -> m::AKind {
                use m::AKind::*;
                match k { 0 => Note, 1 => Reasoning, 2 => Plan, 3 => Command, 4 => FileChange, 5 => Tool, 6 => WebSearch, 7 => Image, 8 => Agent, 9 => Notice, _ => panic!("kind") }
            }
            fn status(s: usize) -> m::AStatus {
                use m::AStatus::*;
                match s { 0 => Pending, 1 => Accepted, 2 => Declined, 3 => Expired, _ => panic!("status") }
            }
            pub fn build(a: &[ActRow], b: &[ApprRow]) -> (Vec<m::Act>, Vec<m::Appr>) {
                (a.iter().map(|(k, id)| m::Act { id: id.clone(), kind: kind(*k) }).collect(),
                 b.iter().map(|(id, auto, s)| m::Appr { item_id: id.clone(), auto: *auto, status: status(*s) }).collect())
            }
            pub fn answer(a: &[ActRow], b: &[ApprRow]) -> String {
                let (acts, apprs) = build(a, b);
                let kept: Vec<String> = m::unlisted_auto_approvals(&acts, &apprs).iter().map(|i| i.to_string()).collect();
                let shown: String = m::approvals_shown_in_rows(&acts, &apprs).iter().map(|&f| if f { '1' } else { '0' }).collect();
                format!("u{};s{shown}", kept.join(","))
            }
            pub fn is_tool(k: usize) -> u8 { m::is_tool_kind(kind(k)) as u8 }
        }
    };
}
lane!(h, hand);
lane!(p, sol);

fn cases() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut t = line.split(' ');
        let mut next = || t.next().unwrap();
        if next() == "K" {
            let k: usize = next().parse().unwrap();
            println!("{}|{}", h::is_tool(k), p::is_tool(k));
            continue;
        }
        let n: usize = next().parse().unwrap();
        let a: Vec<ActRow> = (0..n).map(|_| { let k = next().parse().unwrap(); (k, decode(next())) }).collect();
        let m: usize = next().parse().unwrap();
        let b: Vec<ApprRow> = (0..m).map(|_| { let id = decode(next()); let auto = next() == "1"; (id, auto, next().parse().unwrap()) }).collect();
        println!("{}|{}", h::answer(&a, &b), p::answer(&a, &b));
    }
}

// Cells: activities cycle through all ten kinds; every approval points at an activity id (two per id in the last half),
// so the kept set mixes "no tool row" and "a later approval of the same item". `candidates` approvals are auto + accepted.
fn cell(name: &str) -> (Vec<ActRow>, Vec<ApprRow>) {
    let (activities, approvals, candidates) = match name {
        "unlisted-S" => (20, 4, 0),
        "unlisted-M" | "shown-M" => (200, 40, 10),
        "unlisted-L" => (5000, 1000, 250),
        other => panic!("unknown cell {other}"),
    };
    let a = (0..activities).map(|i| (i % 10, format!("item-{i:06}"))).collect();
    let every = if candidates == 0 { 0 } else { approvals / candidates };
    let b = (0..approvals).map(|i| (format!("item-{:06}", (i * 3) % (approvals * 2 / 3 + 1)), every > 0 && i % every == 0, 1)).collect();
    (a, b)
}

fn bench(lane: &str, name: &str, calls: usize, mut run: impl FnMut()) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 0..calls { run(); }
    let ns = start.elapsed().as_nanos();
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    println!(r#"{{"lane":"{lane}","cell":"{name}","ns":{ns},"allocs_per_call":{},"peak_heap_bytes":{peak}}}"#, allocs as f64 / calls as f64);
}

macro_rules! perf_lane {
    ($l:ident, $m:ident, $lane:expr, $name:expr, $calls:expr) => {{
        let (a, b) = cell($name);
        let (acts, apprs) = $l::build(&a, &b);
        if $name == "shown-M" {
            bench($lane, $name, $calls, || { black_box($m::approvals_shown_in_rows(black_box(&acts), black_box(&apprs))); });
        } else {
            bench($lane, $name, $calls, || { black_box($m::unlisted_auto_approvals(black_box(&acts), black_box(&apprs))); });
        }
    }};
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => cases(),
        Some("perf") => {
            let name = args[2].as_str();
            let calls: usize = args[3].parse().unwrap();
            match args[4].as_str() {
                "hand" => perf_lane!(h, hand, "hand", name, calls),
                "pruv" => perf_lane!(p, sol, "pruv", name, calls),
                other => panic!("lane {other}"),
            }
        }
        _ => panic!("usage: runner cases | perf <cell> <calls> <hand|pruv>"),
    }
}
