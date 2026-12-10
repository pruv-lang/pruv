#![allow(dead_code, unused_imports)]
// LMAP-ACX harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes
// (alternating); `mem <n> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads the max RSS
// of that process). The compiled Pruv module is @SOL@, the hand Rust @HAND@. Texts are hex UTF-8 (`-` is empty).
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
// S 0 hex   stripMarkers(text)                  -> S<hex>
// P s hex   splitProgress(text, s), s = streaming -> S<body hex>;W<progress hex>,..;B<endsWithProgress>
macro_rules! split_out {
    ($r:expr) => {{
        let r = $r;
        let words: Vec<String> = r.progress.iter().map(|w| hx(w.as_str().as_bytes())).collect();
        format!("S{};W{};B{}", hx(r.body.as_str().as_bytes()), words.join(","), r.ends_with_progress as u8)
    }};
}
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let s = w[1] == "1";
    let t = unhex(w[2]);
    let (h, p) = match w[0] {
        "S" => ("S".to_string() + &hx(hand::strip_markers(&t).as_bytes()),
                "S".to_string() + &hx(sol::strip_markers(&t).as_str().as_bytes())),
        "P" => (split_out!(hand::split_progress(&t, s)), split_out!(sol::split_progress(&t, s))),
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const PROSE: [&str; 8] = ["파일을 읽었다.", "Checked the build.", "다음 단계로 간다!", "테스트가 통과했나?", "설정을 바꿨다。",
    "잠깐 기다려…", "plain body text with some words", "본문 한 줄"];

// n replies of 8..40 lines: prose, marked progress lines, inline " › " runs, blank runs, a fence, a table, a list, a quote
fn inputs(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let r = xs(&mut s);
        let mut t = String::new();
        for k in 0..(8 + r % 33) {
            if k > 0 { t.push('\n'); }
            let q = xs(&mut s);
            let w = PROSE[((q >> 8) % 8) as usize];
            match q % 12 {
                0 | 1 | 2 => { t.push_str("› "); t.push_str(w); }
                3 => { t.push_str(w); t.push_str(" › "); t.push_str(PROSE[((q >> 16) % 8) as usize]); }
                4 => {}
                5 => { t.push_str("```ts\n› inside a fence\n```"); }
                6 => { t.push_str("| a | b |\n|---|:-:|\n| › x | y |"); }
                7 => { t.push_str("- › list item"); }
                8 => { t.push_str("> › quoted"); }
                _ => t.push_str(w),
            }
        }
        out.push(t);
    }
    out
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn run_lane(lane: &str, it: &[String]) -> u64 {
    macro_rules! strip {
        ($m:ident) => { it.iter().map(|t| $m::strip_markers(black_box(t)).as_str().len() as u64).sum() };
    }
    macro_rules! split {
        ($m:ident) => {
            it.iter().map(|t| {
                let r = $m::split_progress(black_box(t), false);
                (r.body.as_str().len() + r.progress.len()) as u64 + r.ends_with_progress as u64
            }).sum()
        };
    }
    match lane {
        "strip_hand" => strip!(hand),
        "strip_pruv" => strip!(sol),
        "split_hand" => split!(hand),
        "split_pruv" => split!(sol),
        _ => panic!("bad lane {lane}"),
    }
}

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    for lane in ["strip", "split"] {
        let names = [format!("{lane}_hand"), format!("{lane}_pruv")];
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0u64; 2];
        for k in 0..2 { black_box(run_lane(&names[k], &it)); }
        for r in 0..rounds {
            for j in 0..2 {
                let k = (r + j) % 2;
                let t = Instant::now();
                sums[k] = black_box(run_lane(&names[k], &it));
                times[k].push(t.elapsed().as_nanos());
            }
        }
        for k in 0..2 {
            println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{},\"check\":{}}}", names[k], median(times[k].clone()), sums[k]);
        }
    }
}

fn mem(n: usize, lane: &str) {
    let it = inputs(n);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let live0 = LIVE.load(Ordering::Relaxed);
    PEAK.store(live0, Ordering::Relaxed);
    black_box(run_lane(lane, &it));
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live0);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
