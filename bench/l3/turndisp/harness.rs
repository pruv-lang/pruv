// `runner cases <file>` prints `hand_answer|pruv_answer` per packet line; `runner perf <name> <rounds> <calls> <hand|pruv> <packet file>` times one input.
// A packet line is "<growing> <at> <Turn fields>". run.py generates the two decoders (the DECODERS line below) from the declarations of root.pruv,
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

fn hx(out: &mut String, s: &str) {
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
}

// One answer in the judge's text form; the same lines for the hand and the Pruv results.
macro_rules! answer {
    ($m:ident, $t:expr, $growing:expr, $at:expr) => {{
        let v = $m::turn_display($t, $growing);
        let joined = $m::display_text(&v);
        let folds = $m::folds_as_progress($t, $at);
        let mut o = String::from("B");
        hx(&mut o, v.body.as_str());
        o.push_str(" N");
        for n in v.notes.iter() {
            hx(&mut o, n.id.as_str());
            o.push(',');
            hx(&mut o, n.text.as_str());
            write!(o, ",{};", n.truncated as u8).unwrap();
        }
        o.push_str(" L");
        match &v.live { Some(s) => { o.push('+'); hx(&mut o, s.as_str()); } None => o.push('-') }
        o.push_str(" A");
        match &v.last { Some(s) => { o.push('+'); hx(&mut o, s.as_str()); } None => o.push('-') }
        o.push_str(" P");
        for p in v.reply_progress.iter() { hx(&mut o, p.as_str()); o.push(','); }
        o.push_str(" D");
        hx(&mut o, joined.as_str());
        write!(o, " F{}", folds as u8).unwrap();
        o
    }};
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
                let growing = bool_(&mut f);
                let at = usize_(&mut f);
                let t = dec_hand::Turn_(&mut f);
                assert!(f.next().is_none(), "trailing packet fields");
                let mut f = line.split_ascii_whitespace();
                bool_(&mut f);
                usize_(&mut f);
                let pt = dec_sol::Turn_(&mut f);
                let h = answer!(hand, &t, growing, at);
                let p = answer!(sol, &pt, growing, at);
                println!("{h}|{p}");
            }
        }
        Some("perf") => {
            let name = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            let lane = args[5].as_str();
            let line = std::fs::read_to_string(&args[6]).unwrap();
            let mut f = line.split_ascii_whitespace();
            let growing = bool_(&mut f);
            usize_(&mut f);
            assert!(rounds > 0 && calls > 0);
            // timed: the result is dropped as returned.
            if lane == "hand" {
                let t = dec_hand::Turn_(&mut f);
                if name.starts_with("display") {
                    let v = hand::turn_display(&t, growing);
                    bench(lane, name, rounds, calls, || { black_box(hand::display_text(black_box(&v))); });
                } else {
                    bench(lane, name, rounds, calls, || { black_box(hand::turn_display(black_box(&t), black_box(growing))); });
                }
            } else {
                let t = dec_sol::Turn_(&mut f);
                if name.starts_with("display") {
                    let v = sol::turn_display(&t, growing);
                    bench(lane, name, rounds, calls, || { black_box(sol::display_text(black_box(&v))); });
                } else {
                    bench(lane, name, rounds, calls, || { black_box(sol::turn_display(black_box(&t), black_box(growing))); });
                }
            }
        }
        _ => panic!("usage: runner cases <file> | perf <name> <rounds> <calls> <hand|pruv> <packet file>"),
    }
}
