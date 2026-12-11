#![allow(dead_code, unused_variables, unused_parens)]

#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static METER: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

fn bytes(hex: &str) -> Vec<u8> {
    if hex == "-" { return Vec::new(); }
    assert_eq!(hex.len() % 2, 0);
    (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

// "x" + hex, so an empty string is still one item.
fn hex(value: &str) -> String {
    let mut out = String::from("x");
    for byte in value.bytes() {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn list(items: Vec<String>) -> String {
    if items.is_empty() { "-".to_string() } else { items.join(",") }
}

// The host decodes the whole Git output once (lossy UTF-8).
macro_rules! common {
    ($port:ident, $op:expr, $bytes:expr, $arg:expr) => {{
        use $port as p;
        let text = String::from_utf8_lossy($bytes);
        let text: &str = &text;
        match $op {
            "change-list" => p::change_list().to_string(),
            "ref" => i64::from(p::ref_part_keeps(text)).to_string(),
            "names" => list(p::names(text).iter().map(|name| hex(name)).collect()),
            "status" => {
                let cap: Option<usize> = if $arg == "n" { None } else { Some($arg.parse().unwrap()) };
                let result = p::status_pairs(text, cap);
                format!("{}:{}", i64::from(result.overflow), list(result.changes.iter()
                    .map(|c| format!("{},{}", hex(&c.status), hex(&c.path))).collect()))
            }
            "numstat" => list(p::numstat(text).iter()
                .map(|e| format!("{},{},{}", hex(&e.path), e.added, e.removed)).collect()),
            "tree" => list(p::tree(text, $arg == "1").iter().map(|e| {
                let kind = match e.kind {
                    p::EntryKind::File => "file",
                    p::EntryKind::Exec => "exec",
                    p::EntryKind::Link => "link",
                };
                let size = e.size.map_or_else(|| "n".to_string(), |n| n.to_string());
                format!("{},{kind},{},{size}", hex(&e.path), hex(&e.oid))
            }).collect()),
            _ => unreachable!(),
        }
    }};
}

fn perf_input(cell: &str, n: usize) -> String {
    let mut text = String::new();
    for i in 0..n {
        let path = i % (n / 2).max(1);
        match cell {
            "names-L" => write!(text, "작업/{path}\0").unwrap(),
            "status_pairs-M" | "status_pairs-L" => write!(text, "M\0작업/{path}\0").unwrap(),
            "numstat-M" => write!(text, "12\t3\t작업/{i}\0").unwrap(),
            "tree-M" | "tree-L" => write!(text,
                "100644 blob 0123456789abcdef0123456789abcdef01234567      12\t작업/{i}\0").unwrap(),
            _ => unreachable!(),
        }
    }
    text
}

macro_rules! bench {
    ($port:ident, $cell:expr, $text:expr) => {{
        use $port as p;
        match $cell {
            "names-L" => { black_box(p::names($text)); }
            "status_pairs-M" | "status_pairs-L" => { black_box(p::status_pairs($text, None)); }
            "numstat-M" => { black_box(p::numstat($text)); }
            "tree-M" | "tree-L" => { black_box(p::tree($text, true)); }
            _ => unreachable!(),
        }
    }};
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        let cell = args[3].as_str();
        let n: usize = args[4].parse().unwrap();
        let text = perf_input(cell, n);
        let loops = (250_000 / n).clamp(3, 2_000);
        let baseline = LIVE.load(Relaxed);
        PEAK.store(baseline, Relaxed);
        let before = ALLOCS.load(Relaxed);
        let start = Instant::now();
        for _ in 0..loops {
            let input = black_box(text.as_str());
            if args[2] == "hand" { bench!(hand, cell, input); }
            else { bench!(solution, cell, input); }
        }
        let ns = start.elapsed().as_secs_f64() * 1e9 / loops as f64;
        println!("{ns} {} {}", ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline);
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let op = words.next().unwrap();
        let bytes = bytes(words.next().unwrap_or("-"));
        let arg = words.next().unwrap_or("0");
        assert!(words.next().is_none());
        println!("{}|{}", common!(hand, op, &bytes, arg), common!(solution, op, &bytes, arg));
    }
}
