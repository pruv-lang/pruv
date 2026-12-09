// `runner cases <file>` prints `hand_hex|pruv_hex` per packet line; `runner perf <name> <rounds> <calls> <hand|pruv> <packet file>` times one input.
// A packet line is "<contract> <View fields> <Rev fields>". run.py generates the two decoders (the DECODERS line below) from the declarations of root.pruv,
// once for the hand types and once for the Pruv bindings, so no lane converts the other lane's records.
#![allow(non_snake_case, dead_code)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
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

type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn String_(f: &mut It) -> String {
    let hex = take(f).strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn bool_(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn usize_(f: &mut It) -> usize { take(f).parse().unwrap() }
fn i64_(f: &mut It) -> i64 { take(f).parse().unwrap() }
fn opt<T>(f: &mut It, one: impl FnOnce(&mut It) -> T) -> Option<T> { match take(f) { "-" => None, "+" => Some(one(f)), x => panic!("bad option {x}") } }
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = usize_(f); (0..n).map(|_| one(f)).collect() }

@DECODERS@

fn hex(s: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * s.len());
    out.push('x');
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut()) {
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..calls { run(); }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    times.sort_unstable();
    println!(r#"{{"lane":"{lane}","cell":"{cell_name}","median_ns":{},"allocs_per_round":{},"peak_heap_bytes":{peak}}}"#,
             times[rounds / 2], allocs as f64 / rounds as f64);
}


fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            let packet = std::fs::read_to_string(&args[2]).unwrap();
            for line in packet.lines() {
                let mut f = line.split_ascii_whitespace();
                let contract = usize_(&mut f);
                let (v, rev) = (dec_hand::View_(&mut f), dec_hand::Rev_(&mut f));
                assert!(f.next().is_none(), "trailing packet fields");
                let mut f = line.split_ascii_whitespace();
                usize_(&mut f);
                let (pv, prev) = (dec_sol::View_(&mut f), dec_sol::Rev_(&mut f));
                let h = hand::view_of(&v, &rev, contract);
                let p = sol::view_of(&pv, &prev, contract);
                #[cfg(llvm)]
                let p = p.as_str().to_string();
                println!("{}|{}", hex(&h), hex(&p));
            }
        }
        Some("perf") => {
            let name = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            let lane = args[5].as_str();
            let line = std::fs::read_to_string(&args[6]).unwrap();
            let mut f = line.split_ascii_whitespace();
            let contract = usize_(&mut f);
            assert!(rounds > 0 && calls > 0);
            // timed: the shaped text is dropped as returned (no copy).
            if lane == "hand" {
                let (v, rev) = (dec_hand::View_(&mut f), dec_hand::Rev_(&mut f));
                bench(lane, name, rounds, calls, || { black_box(hand::view_of(black_box(&v), black_box(&rev), black_box(contract))); });
            } else {
                let (v, rev) = (dec_sol::View_(&mut f), dec_sol::Rev_(&mut f));
                bench(lane, name, rounds, calls, || { black_box(sol::view_of(black_box(&v), black_box(&rev), black_box(contract))); });
            }
        }
        _ => panic!("usage: runner cases <file> | perf <name> <rounds> <calls> <hand|pruv> <packet file>"),
    }
}
