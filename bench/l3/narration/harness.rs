#![allow(dead_code, unused_imports)]
// LMAP-AA harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@ (everything above the ENTRIES line on rs/llvm) and @TXT@ (the progress entry, a bare
// Vec<String> result: the same file on rs/rust, a stub on rs/llvm where it waits, so TXT_WAIT is true).
// The hand Rust is @HAND@. Texts are hex UTF-8 (`-` is the empty text). A Pruv String result is read through @SB@:
// `.as_bytes()` on rs/rust, `.as_slice()` of the PruvOwned<u8> the rs/llvm entry returns.
#[path = "@SOL@"] mod sol;
#[path = "@TXT@"] mod txt;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const TXT_WAIT: bool = @TXTWAIT@;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn words(v: Vec<String>) -> String {
    let mut out = String::from("W");
    for (k, w) in v.iter().enumerate() {
        if k > 0 { out.push(','); }
        out.push_str(&hx(w.as_bytes()));
    }
    out
}
fn flag(b: bool) -> String { if b { "B1".into() } else { "B0".into() } }

// S 0 hex   stripMarkers(text)
// B s hex   splitProgress(text, s).body
// E s hex   splitProgress(text, s).endsWithProgress
// P s hex   splitProgress(text, s).progress
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let s = w[1] == "1";
    let t = unhex(w[2]);
    let (h, p) = match w[0] {
        "S" => ("S".to_string() + &hx(hand::strip_markers(&t).as_bytes()), "S".to_string() + &hx(sol::strip_markers(&t)@SB@)),
        "B" => ("S".to_string() + &hx(hand::split_progress_body(&t, s).as_bytes()), "S".to_string() + &hx(sol::split_progress_body(&t, s)@SB@)),
        "E" => (flag(hand::split_progress_ends(&t, s)), flag(sol::split_progress_ends(&t, s))),
        "P" => (words(hand::split_progress_progress(&t, s)),
                if TXT_WAIT { "wait".into() } else { words(txt::split_progress_progress(&t, s)) }),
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

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("strip_hand", Box::new(|| (0..n).map(|i| hand::strip_markers(black_box(&it[i])).len() as u64).sum())),
        ("strip_pruv", Box::new(|| (0..n).map(|i| sol::strip_markers(black_box(&it[i]))@SB@.len() as u64).sum())),
        ("body_hand", Box::new(|| (0..n).map(|i| hand::split_progress_body(black_box(&it[i]), false).len() as u64).sum())),
        ("body_pruv", Box::new(|| (0..n).map(|i| sol::split_progress_body(black_box(&it[i]), false)@SB@.len() as u64).sum())),
        ("ends_hand", Box::new(|| (0..n).map(|i| hand::split_progress_ends(black_box(&it[i]), true) as u64).sum())),
        ("ends_pruv", Box::new(|| (0..n).map(|i| sol::split_progress_ends(black_box(&it[i]), true) as u64).sum())),
        ("progress_hand", Box::new(|| (0..n).map(|i| hand::split_progress_progress(black_box(&it[i]), false).len() as u64).sum())),
    ];
    if !TXT_WAIT {
        lanes.push(("progress_pruv", Box::new(|| (0..n).map(|i| txt::split_progress_progress(black_box(&it[i]), false).len() as u64).sum())));
    }
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / n as f64);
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
