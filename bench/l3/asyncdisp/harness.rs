// `runner cases <file>` prints `hand_answer|pruv_answer` per packet line; `runner perf <name> <rounds> <calls> <hand|pruv> <packet file>` times one input.
// A packet line is "<lang 0 ko / 1 en> x<hex text>".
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

fn decode_line(line: &str) -> (bool, String) {
    let (lang, hex) = line.split_once(' ').expect("two packet fields");
    let hex = hex.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    (lang == "1", String::from_utf8(bytes).unwrap())
}

fn hx(out: &mut String, s: &str) {
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
}

// One answer in the judge's text form; the same lines for the hand and the Pruv results.
macro_rules! answer {
    ($m:ident, $text:expr, $en:expr) => {{
        let shown = $m::async_reply_display($text, if $en { $m::Lang::En } else { $m::Lang::Ko });
        let mut o = String::from("D");
        hx(&mut o, shown.as_str());
        o.push_str(" R");
        match $m::parse_async_reply($text) {
            None => o.push('-'),
            Some(rows) => {
                for r in rows.iter() {
                    hx(&mut o, r.question.as_str());
                    o.push(',');
                    hx(&mut o, r.answer.as_str());
                    o.push(',');
                    match &r.item_id { Some(s) => { o.push('+'); hx(&mut o, s.as_str()); } None => o.push('-') }
                    o.push(',');
                    match &r.index { Some(n) => { write!(o, "{n}").unwrap(); } None => o.push('-') }
                    o.push(';');
                }
            }
        }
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
                let (en, text) = decode_line(line);
                let h = answer!(hand, &text, en);
                let p = answer!(sol, &text, en);
                println!("{h}|{p}");
            }
        }
        Some("perf") => {
            let name = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            let lane = args[5].as_str();
            let line = std::fs::read_to_string(&args[6]).unwrap();
            let (en, text) = decode_line(line.trim_end());
            let text = text.as_str();
            assert!(rounds > 0 && calls > 0);
            // timed: the result is dropped as returned.
            let parse = name.starts_with("parse");
            if lane == "hand" {
                if parse {
                    bench(lane, name, rounds, calls, || { black_box(hand::parse_async_reply(black_box(text))); });
                } else {
                    bench(lane, name, rounds, calls, || { black_box(hand::async_reply_display(black_box(text), if black_box(en) { hand::Lang::En } else { hand::Lang::Ko })); });
                }
            } else if parse {
                bench(lane, name, rounds, calls, || { black_box(sol::parse_async_reply(black_box(text))); });
            } else {
                bench(lane, name, rounds, calls, || { black_box(sol::async_reply_display(black_box(text), if black_box(en) { sol::Lang::En } else { sol::Lang::Ko })); });
            }
        }
        _ => panic!("usage: runner cases <file> | perf <name> <rounds> <calls> <hand|pruv> <packet file>"),
    }
}
