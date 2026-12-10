#![allow(dead_code, unused_imports)]
// LMAP-T harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes in
// alternation; `mem <n> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads the max RSS
// of that process). The compiled Pruv module is @SOL@, the hand Rust @HAND@.
// Words are `x` + hex of their UTF-8 bytes (so the empty word is `x`).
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

fn unhex(w: &str) -> String {
    let h = &w[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{b:02x}")); } o }
/// pieces -> `count:word,word` (each word hex).
fn words(list: &[String]) -> String {
    format!("{}:{}", list.len(), list.iter().map(|w| hex(w)).collect::<Vec<_>>().join(","))
}

// T max text      splitText(text, max)
// J parts...      joinRangeParts(parts)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "T" => {
            let max: usize = w[1].parse().unwrap();
            let text = unhex(w[2]);
            format!("{}|{}", words(&hand::split_text(&text, max)), words(&sol::split_text(&text, max)))
        }
        "J" => {
            let parts: Vec<String> = w[1..].iter().map(|x| unhex(x)).collect();
            let h = hex(&hand::join_range_parts(&parts));
            format!("{}|{}", h, hex(sol::join_range_parts(&parts).as_str()))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const TOKENS: [&str; 10] = ["word", "longerword", " ", " ", "\n", "\n\n", "한글", "é", "🦀", "3-5,"];

/// n texts of 20..=600 units' worth of tokens (pages of prose), and n range lists of 1..=150 parts.
fn texts(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        let k = 5 + (xs(&mut s) % 150) as usize;
        (0..k).map(|_| TOKENS[(xs(&mut s) % TOKENS.len() as u64) as usize]).collect::<String>()
    }).collect()
}
fn lists(n: usize) -> Vec<Vec<String>> {
    let mut s: u64 = 0xD1B54A32D192ED03;
    (0..n).map(|_| {
        let k = 1 + (xs(&mut s) % 150) as usize;
        let mut page: u64 = 1;
        (0..k).map(|_| {
            page += 1 + xs(&mut s) % 3;
            if xs(&mut s) % 2 == 0 { format!("{page}") } else { let a = page; page += 1 + xs(&mut s) % 5; format!("{a}-{page}") }
        }).collect()
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn total(list: &[String]) -> u64 { list.len() as u64 + list.iter().map(|w| w.len() as u64).sum::<u64>() }

type Lane<'a> = (&'static str, Box<dyn Fn() -> u64 + 'a>);

// each Pruv lane follows its hand lane
fn lanes<'a>(t: &'a [String], l: &'a [Vec<String>]) -> Vec<Lane<'a>> {
    let max: usize = 40;
    vec![
        ("split_hand", Box::new(move || t.iter().map(|v| total(&hand::split_text(black_box(v), max))).sum())),
        ("split_pruv", Box::new(move || t.iter().map(|v| total(&sol::split_text(black_box(v), max))).sum())),
        ("join_hand", Box::new(move || l.iter().map(|v| hand::join_range_parts(black_box(v)).len() as u64).sum())),
        ("join_pruv", Box::new(move || l.iter().map(|v| sol::join_range_parts(black_box(v)).len() as u64).sum())),
    ]
}

fn perf(rounds: usize, n: usize) {
    let t = texts(n);
    let l = lists(n);
    let all = lanes(&t, &l);
    for pair in all.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0u64; 2];
        for j in 0..2 { black_box(pair[j].1()); }
        for r in 0..rounds {
            for k in 0..2 {
                let j = (r + k) % 2;
                let start = Instant::now();
                sums[j] = black_box(pair[j].1());
                times[j].push(start.elapsed().as_nanos());
            }
        }
        for j in 0..2 {
            let m = median(times[j].clone());
            println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{m},\"check\":{}}}", pair[j].0, sums[j]);
        }
    }
}

fn mem(n: usize, lane: &str) {
    let t = texts(n);
    let l = lists(n);
    let all = lanes(&t, &l);
    let run = &all.iter().find(|x| x.0 == lane).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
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
