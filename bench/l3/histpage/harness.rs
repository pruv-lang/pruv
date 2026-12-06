#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc_zeroed(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn checksum(values: &[i64]) -> u64 {
    values.iter().fold(values.len() as u64, |sum, &n| sum.wrapping_mul(31).wrapping_add(n as u64))
}


use std::io::{self, BufRead};

fn decode(word: &str) -> String {
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

trait ByteView {
    fn byte_view(&self) -> &[u8];
}

impl ByteView for String {
    fn byte_view(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(pruv_llvm)]
impl ByteView for sol::pruv_owned::PruvOwned<u8> {
    fn byte_view(&self) -> &[u8] { self.as_slice() }
}

fn host_byte(text: &str, position: i64) -> Option<usize> {
    let mut units = 0;
    for (byte, ch) in text.char_indices() {
        if units == position { return Some(byte); }
        units += ch.len_utf16() as i64;
    }
    (units == position).then_some(text.len())
}

fn hex(text: &[u8]) -> String {
    if text.is_empty() { return "-".into(); }
    use std::fmt::Write;
    let mut out = String::new();
    for byte in text { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn input<'a>(words: &mut impl Iterator<Item = &'a str>) -> String {
    decode(words.next().unwrap())
}

fn number<'a>(words: &mut impl Iterator<Item = &'a str>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

fn flag<'a>(words: &mut impl Iterator<Item = &'a str>) -> bool {
    number(words) != 0
}

fn window_input<'a>(words: &mut impl Iterator<Item = &'a str>) -> (i64, i64, Vec<String>) {
    let (offset, budget, n) = (number(words), number(words), number(words));
    (offset, budget, (0..n).map(|_| input(words)).collect())
}

macro_rules! entry {
    ($m:ident, $w:expr) => {{
        let (state, kind, target) = (input($w), input($w), input($w));
        let (has_exit, exit, tail, truncated) = (flag($w), number($w), input($w), flag($w));
        $m::entry_text(&state, &kind, &target, has_exit, exit, &tail, truncated)
    }};
}

macro_rules! check {
    ($m:ident, $line:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        let w = &mut words;
        match w.next().unwrap() {
            "units" => $m::text_units(&input(w)).to_string(),
            "start" => $m::page_start(&input(w), number(w), number(w), number(w)).to_string(),
            "next" => $m::next_offset(number(w), number(w)).to_string(),
            "part" => $m::part_code(flag(w), &input(w)).to_string(),
            "entry" => hex(entry!($m, w).byte_view()),
            "clip" => $m::clip_len(&input(w), number(w)).to_string(),
            "kind" => $m::queue_kind(flag(w), flag(w), flag(w), flag(w), flag(w)).to_string(),
            "flags" => $m::queue_flags(&input(w), number(w), flag(w), flag(w), &input(w), &input(w), number(w)).to_string(),
            "trim" => u8::from($m::trim_truncated(flag(w), &input(w), number(w))).to_string(),
            "window" => {
                use std::fmt::Write;
                let (offset, budget, entries) = window_input(w);
                let window = $m::activity_window(&entries, offset, budget);
                let mut out = format!("{} {} {}", window.from, window.total, hex(window.text.as_bytes()));
                let start = $m::page_start(&window.text, offset, window.from, window.total);
                for end in w.map(|end| end.parse::<i64>().unwrap()) {
                    // Host slicing after the TypeScript fitSlice end adjustment.
                    let from_byte = host_byte(&window.text, start - window.from);
                    let end_byte = host_byte(&window.text, end - window.from);
                    let next = $m::next_offset(end, window.total);
                    match (from_byte, end_byte) {
                        (Some(from), Some(to)) if from <= to => {
                            write!(out, " {start},{end},{next},{}", hex(&window.text.as_bytes()[from..to])).unwrap();
                        }
                        _ => out.push_str(" invalid-page-range"),
                    }
                }
                out
            }
            op => panic!("unknown operation {op}"),
        }
    }};
}

fn ends(bytes: &[u8]) -> u64 {
    let bytes = black_box(bytes);
    checksum(&[bytes.len() as i64, i64::from(*bytes.first().unwrap_or(&0)),
        i64::from(*bytes.last().unwrap_or(&0))])
}

fn sample(iterations: u64, digest: u64, mut call: impl FnMut() -> u64) {
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut sum = digest;
    for _ in 0..iterations { sum = sum.wrapping_add(black_box(call())); }
    let ns = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - before;
    println!("{} {} {sum}", ns as f64 / iterations as f64, allocations as f64 / iterations as f64);
}

macro_rules! perf {
    ($m:ident, $line:expr, $iterations:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        let w = &mut words;
        match w.next().unwrap() {
            "window" => {
                let (offset, budget, entries) = window_input(w);
                let call = || $m::activity_window(black_box(&entries), black_box(offset), black_box(budget));
                let window = call();
                let digest = checksum(&[window.from, window.total]) ^ digest_text(window.text.as_bytes());
                sample($iterations, digest, || {
                    let window = call();
                    ends(window.text.as_bytes()) ^ checksum(&[window.from, window.total])
                });
            }
            "entry" => {
                let (state, kind, target) = (input(w), input(w), input(w));
                let (has_exit, exit, tail, truncated) = (flag(w), number(w), input(w), flag(w));
                let call = || $m::entry_text(black_box(&state), black_box(&kind), black_box(&target),
                    black_box(has_exit), black_box(exit), black_box(&tail), black_box(truncated));
                sample($iterations, digest_text(call().byte_view()), || ends(call().byte_view()));
            }
            "clip" => {
                let (text, chars) = (input(w), number(w));
                sample($iterations, 0, || $m::clip_len(black_box(&text), black_box(chars)) as u64);
            }
            op => panic!("unknown smoke operation {op}"),
        }
    }};
}

fn digest_text(text: &[u8]) -> u64 {
    text.iter().copied().fold(text.len() as u64, |sum, b| sum.wrapping_mul(31).wrapping_add(u64::from(b)))
}

fn main() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    let mut args = std::env::args().skip(1);
    if let Some(lane) = args.next() {
        let iterations = args.next().unwrap().parse().unwrap();
        let line = lines.next().unwrap().unwrap();
        match lane.as_str() {
            "hand" => perf!(hand, line, iterations),
            #[cfg(not(hand_only))]
            "pruv" => perf!(sol, line, iterations),
            _ => panic!("unknown lane {lane}"),
        }
    } else {
        for line in lines {
            let line = line.unwrap();
            let hand = check!(hand, line);
            #[cfg(not(hand_only))]
            println!("{hand}\t{}", check!(sol, line));
            #[cfg(hand_only)]
            println!("{hand}");
        }
    }
}
