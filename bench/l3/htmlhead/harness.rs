#![allow(dead_code, unused_imports)]
// LMAP-AF harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// Compiled Pruv module: @SOL@ (root.pruv, or a stub when the back end cannot build it: HAVE = false and every line
// prints `wait`). Hand Rust: @HAND@. The Number crate `jsnum` comes in through `--extern`.
// Case line: `<op> <flag> <hex>` (`~` = empty). Canonical lines as judge.mjs prints them.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

const HAVE: bool = @HAVE@;

fn unhex(s: &str) -> Vec<u8> {
    if s == "~" { return Vec::new(); }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

fn off(r: Option<i64>) -> String { r.map(|v| v.to_string()).unwrap_or_else(|| "N".into()) }
fn b01(x: bool) -> String { (if x { "1" } else { "0" }).into() }
fn boxl(flag: bool, w: f64, h: f64) -> String {
    if flag { format!("{:016x} {:016x}", w.to_bits(), h.to_bits()) } else { "N".into() }
}

fn hand_line(op: &str, f: bool, a: &[u8]) -> String {
    match op {
        "S" => b01(hand::canvas_style_for(std::str::from_utf8(a).unwrap())),
        "O" => off(hand::canvas_style_offset(a, f)),
        "C" => b01(hand::svg_candidate_head(a)),
        "V" => boxl(hand::svg_image_flag(a), hand::svg_image_width(a), hand::svg_image_height(a)),
        _ => panic!("bad op {op}"),
    }
}

fn sol_line(op: &str, f: bool, a: &[u8]) -> String {
    match op {
        "S" => b01(sol::canvas_style_for(std::str::from_utf8(a).unwrap())),
        "O" => off(sol::canvas_style_offset(a, f)),
        "C" => b01(sol::svg_candidate_head(a)),
        "V" => boxl(sol::svg_image_flag(a), sol::svg_image_width(a), sol::svg_image_height(a)),
        _ => panic!("bad op {op}"),
    }
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let f = w[1] == "1";
    let a = unhex(w[2]);
    let h = hand_line(w[0], f, &a);
    format!("{}|{}", h, if HAVE { sol_line(w[0], f, &a) } else { "wait".into() })
}

// Deterministic perf input: an SVG of n bytes (XML declaration, a comment, the root tag with viewBox / width / height,
// then path elements with some non-ASCII text up to n), and a 1024-byte HTML head (doctype, comment, html, head).
fn perf_svg(n: usize) -> Vec<u8> {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- drawn by a test -->\n");
    s.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"640px\" height=\"480\" viewBox=\"0, 0, 1280 960\">\n");
    let mut k = 0u64;
    while s.len() + 80 < n {
        k += 1;
        s.push_str(&format!("<path d=\"M{} {} L{} {}\" fill=\"#{:06x}\"/><text>그림 {k}</text>\n",
            k % 640, k % 480, (k * 7) % 640, (k * 13) % 480, k * 2654435761 % 0xffffff));
    }
    s.push_str("</svg>\n");
    s.into_bytes()
}

fn perf_head() -> Vec<u8> {
    let mut s = String::from("\u{FEFF}<!DOCTYPE html>\n<!-- canvas page -->\n<html lang=\"ko\" data-x='a>b'>\n  <head data-y=\"1\">");
    while s.len() < 1024 { s.push_str("<meta name=\"x\" content=\"y\">"); }
    s.into_bytes()[..1024].to_vec()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let svg = perf_svg(n);
    let head = perf_head();
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = Vec::new();
    lanes.push(("svg_hand", Box::new(|| {
        let s = black_box(&svg[..]);
        hand::svg_image_flag(s) as u64 + hand::svg_image_width(s) as u64 + hand::svg_image_height(s) as u64
    })));
    lanes.push(("offset_hand", Box::new(|| {
        let mut t = 0;
        for _ in 0..64 { t += hand::canvas_style_offset(black_box(&head[..]), false).unwrap_or(-1) as u64; }
        t
    })));
    if HAVE {
        lanes.push(("svg_pruv", Box::new(|| {
            let s = black_box(&svg[..]);
            sol::svg_image_flag(s) as u64 + sol::svg_image_width(s) as u64 + sol::svg_image_height(s) as u64
        })));
        lanes.push(("offset_pruv", Box::new(|| {
            let mut t = 0;
            for _ in 0..64 { t += sol::canvas_style_offset(black_box(&head[..]), false).unwrap_or(-1) as u64; }
            t
        })));
    }
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t0 = Instant::now();
            sum = black_box(f());
            times.push(t0.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"bytes\":{},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}", svg.len());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
