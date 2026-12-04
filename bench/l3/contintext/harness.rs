#![allow(dead_code, unused_imports)]
// LMAP-CQ harness: `cases <file>` prints `<hand>\t<pruv>` per case line (the hex of the result text); `perf <rounds>
// <cell>` times both lanes (cell M = 10 done + 5 verify, L = 10,000 done + 10,000 verify, both languages). The compiled
// Pruv module and hand Rust are the SOL / HAND path slots; OUTIMPL adds the rs/llvm text result type (`PruvOwned<u8>`).
// Encodings as judge.mjs. The host part is here: lang ko -> 0 / en -> 1, and card.verify (absent or a list) flattened
// into labels + planned flags (status 'planned' -> true).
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
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

/// A text result: `String` (hand, rs/rust) or `PruvOwned<u8>` (rs/llvm).
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn text(w: &str) -> String { if w == "-" { String::new() } else { unhex(w) } }
fn list(w: &str) -> Vec<String> { if w == "." { Vec::new() } else { w.split(',').map(text).collect() } }
// card.verify ?? [] flattened: labels and planned flags
fn verify(w: &str) -> (Vec<String>, Vec<bool>) {
    if w == "~" || w == "." { return (Vec::new(), Vec::new()); }
    w.split(',').map(|x| (text(&x[1..]), &x[..1] == "p")).unzip()
}

// T lang round deliverable done verify
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    assert_eq!(w[0], "T", "bad case {line}");
    let lang: i64 = if w[1] == "ko" { 0 } else { 1 };
    let round: i64 = w[2].parse().unwrap();
    let (deliverable, done) = (text(w[3]), list(w[4]));
    let (labels, planned) = verify(w[5]);
    let h = hex(hand::auto_continue_text(&deliverable, &done, &labels, &planned, round, lang).bytes());
    let p = hex(sol::auto_continue_text(&deliverable, &done, &labels, &planned, round, lang).bytes());
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

struct Card { deliverable: String, done: Vec<String>, labels: Vec<String>, planned: Vec<bool> }

// a card with `nd` done lines and `nv` verify items (about half planned), work-card-like lines in both languages
fn card(nd: usize, nv: usize) -> Card {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let lines = ["표 60행을 채운다", "Tests pass on both back ends (rs/rust and rs/llvm)", "README 에 실행 방법을 적는다",
                 "The judge reports 0 unexplained differences", "손 Rust 와 구조 차이 0", "perf smoke on M / L cells",
                 "😀 emoji line", "결과 파일을 work/ 에 남긴다 — 커밋하지 않음"];
    let mut pick = |s: &mut u64| lines[(xs(s) % lines.len() as u64) as usize].to_string();
    let done: Vec<String> = (0..nd).map(|_| pick(&mut s)).collect();
    let labels: Vec<String> = (0..nv).map(|_| pick(&mut s)).collect();
    let planned: Vec<bool> = (0..nv).map(|_| xs(&mut s) % 2 == 0).collect();
    Card { deliverable: "자동 이어가기 글 포팅 (auto-continue text port)".to_string(), done, labels, planned }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (c, reps) = if cell == "M" { (card(10, 5), 20000usize) } else { (card(10_000, 10_000), 20usize) };
    let c: &'static Card = Box::leak(Box::new(c));
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("text_hand", Box::new(move || (0..reps).map(|r| {
            let c = black_box(c);
            hand::auto_continue_text(&c.deliverable, &c.done, &c.labels, &c.planned, 1 + (r % 2) as i64, (r % 2) as i64).bytes().len() as u64
        }).sum())),
        ("text_pruv", Box::new(move || (0..reps).map(|r| {
            let c = black_box(c);
            sol::auto_continue_text(&c.deliverable, &c.done, &c.labels, &c.planned, 1 + (r % 2) as i64, (r % 2) as i64).bytes().len() as u64
        }).sum())),
    ];
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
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
