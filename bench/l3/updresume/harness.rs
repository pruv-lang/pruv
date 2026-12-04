#![allow(dead_code, unused_imports)]
// LMAP-CT harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M = 10,000 calls, L = 1,000,000 calls). The compiled Pruv module and hand Rust are the SOL / HAND path slots.
// Encodings as judge.mjs: `D <stage> <from> <to> <app> <bits>`, stage `x` (not a JobStage) goes to the port as 0, texts
// are the hex of their UTF-8 bytes (`-` empty). Every entry takes i64 / str / bool and returns i64.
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

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

struct Fact { stage: i64, from: String, to: String, app: String, b: [bool; 6] }

macro_rules! decide {
    ($m:ident, $f:expr) => {{
        let f = $f;
        $m::decide_resume(f.stage, &f.from, &f.to, &f.app, f.b[0], f.b[1], f.b[2], f.b[3], f.b[4], f.b[5])
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    assert_eq!(w[0], "D", "bad case {line}");
    let bits: Vec<bool> = w[5].bytes().map(|c| c == b'1').collect();
    let f = Fact { stage: if w[1] == "x" { 0 } else { w[1].parse().unwrap() }, from: unhex(w[2]), to: unhex(w[3]),
                   app: unhex(w[4]), b: [bits[0], bits[1], bits[2], bits[3], bits[4], bits[5]] };
    // the core is also checked against hand directly on the same bools (a mismatch shows as `core!`)
    let (isf, ist) = (f.app == f.from, f.app == f.to);
    let ch = hand::decide_resume_core(f.stage, isf, ist, f.b[0], f.b[1], f.b[2], f.b[3], f.b[4], f.b[5]);
    let cp = sol::decide_resume_core(f.stage, isf, ist, f.b[0], f.b[1], f.b[2], f.b[3], f.b[4], f.b[5]);
    let (h, p) = (decide!(hand, &f), decide!(sol, &f));
    format!("{h}\t{}", if cp == ch { p.to_string() } else { format!("core!{cp}/{ch}") })
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

fn build(s: &mut u64, n: usize) -> String {
    let d = b"0123456789abcdef";
    let mut t = String::from("2026.12.");
    while t.len() < n { t.push(d[(xs(s) % 16) as usize] as char); }
    t
}

// `n` facts: every stage, builds of 16 or 64 bytes; app equal to from, to, both (from == to) or neither; a near-miss app
// differs only in its last byte
fn facts(n: usize) -> Vec<Fact> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let len = if xs(&mut s) % 2 == 0 { 16 } else { 64 };
        let from = build(&mut s, len);
        let to = if xs(&mut s) % 8 == 0 { from.clone() } else { build(&mut s, len) };
        let app = match xs(&mut s) % 4 {
            0 => from.clone(),
            1 => to.clone(),
            2 => { let mut a = to.clone(); a.pop(); a.push('z'); a }
            _ => build(&mut s, len),
        };
        let r = xs(&mut s);
        v.push(Fact { stage: (i % 10) as i64, from, to, app,
                      b: [r & 1 != 0, r & 2 != 0 && r & 8 == 0, r & 4 != 0, r & 16 != 0, r & 32 != 0 && r & 64 == 0, r & 128 != 0] });
    }
    v
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let fs = if cell == "M" { facts(10_000) } else { facts(1_000_000) };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("decide_hand", Box::new(|| black_box(&fs).iter().map(|f| decide!(hand, f) as u64).sum())),
        ("decide_pruv", Box::new(|| black_box(&fs).iter().map(|f| decide!(sol, f) as u64).sum())),
    ];
    // the hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, m, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{sum}}}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
