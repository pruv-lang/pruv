#![allow(dead_code, unused_imports)]
// LMAP-T harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust @HAND@. `sol_join` is @SOLJOIN@: on rs/rust it calls the entry
// `join_range_parts`; on rs/llvm that entry takes a `Vec<String>` (no C ABI, L-LG13), so run.py builds a copy where it
// is not `pub` and the J cells print `wait` while the T cells (`split_text_test`: `str`, `i64`, `[i64]`) run.
// Words are `x` + hex of their UTF-8 bytes (so the empty word is `x`).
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

fn sol_join(parts: &Vec<String>) -> Option<String> { @SOLJOIN@ }
// The `String` result of `split_text_test`: a Rust `String` on rs/rust, `PruvOwned<u8>` (C ABI buffer) on rs/llvm.
@SOLTEXT@

fn unhex(w: &str) -> String {
    let h = &w[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{b:02x}")); } o }
/// joined text + ends -> `count:word,word` (each word hex).
fn words(s: &str, ends: &[i64]) -> String {
    let n = ends[0] as usize;
    let mut out = Vec::new();
    let mut at = 0usize;
    for k in 0..n {
        let e = ends[k + 1] as usize;
        out.push(hex(&s[at..e]));
        at = e;
    }
    format!("{n}:{}", out.join(","))
}

// T max text      splitText(text, max)
// J parts...      joinRangeParts(parts)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "T" => {
            let max: i64 = w[1].parse().unwrap();
            let text = unhex(w[2]);
            let (mut eh, mut ep) = (vec![0i64; text.len() + 1], vec![0i64; text.len() + 1]);
            let th = hand::split_text_test(&text, max, &mut eh);
            let tp = sol::split_text_test(&text, max, &mut ep);
            format!("{}|{}", words(&th, &eh), words(&sol_text(tp), &ep))
        }
        "J" => {
            let parts: Vec<String> = w[1..].iter().map(|x| unhex(x)).collect();
            let h = hex(&hand::join_range_parts(&parts));
            format!("{}|{}", h, sol_join(&parts).map_or("wait".to_string(), |s| hex(&s)))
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

fn perf(rounds: usize, n: usize) {
    let t = texts(n);
    let l = lists(n);
    let max: i64 = 40;
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("split_hand", Box::new(|| { let mut e = vec![0i64; 4096]; t.iter().map(|v| hand::split_text_test(black_box(v), max, &mut e[..v.len() + 1]).len() as u64 + e[0] as u64).sum() })),
        ("split_pruv", Box::new(|| { let mut e = vec![0i64; 4096]; t.iter().map(|v| sol::split_text_test(black_box(v), max, &mut e[..v.len() + 1]).len() as u64 + e[0] as u64).sum() })),
        ("join_hand", Box::new(|| l.iter().map(|v| hand::join_range_parts(black_box(v)).len() as u64).sum())),
    ];
    if sol_join(&Vec::new()).is_some() {
        lanes.push(("join_pruv", Box::new(|| l.iter().map(|v| sol_join(black_box(v)).unwrap().len() as u64).sum())));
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
