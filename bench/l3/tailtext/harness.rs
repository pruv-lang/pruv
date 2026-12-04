#![allow(dead_code, unused_imports)]
// LMAP-CX harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M = 10,000 calls, L = 1,000,000 calls; one_line on 200-byte / 4,096-byte titles of mixed spaces and Hangul at
// max 120; clip_bytes at max 64 on 200-byte texts / max 4,000 on 4,096-byte texts with a 3-byte or a 4-byte char at the
// cut). The compiled Pruv module and hand Rust are the SOL / HAND path slots; OUTIMPL adds the rs/llvm text result type
// (`PruvOwned<u8>`). Encodings as judge.mjs. The host part (`str`, l110) is here: the texts are already strings.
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
fn hex(b: &[u8]) -> String { if b.is_empty() { "-".to_string() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }
fn text(w: &str) -> String { if w == "-" { String::new() } else { unhex(w) } }
fn tf(b: bool) -> String { (if b { "T" } else { "F" }).to_string() }

// O max text | V text | C max text
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "O" => {
            let (max, t): (i64, String) = (w[1].parse().unwrap(), text(w[2]));
            format!("{}\t{}", hex(hand::one_line(&t, max).bytes()), hex(sol::one_line(&t, max).bytes()))
        }
        "V" => {
            let t = text(w[1]);
            format!("{}\t{}", tf(hand::valid_thread(&t)), tf(sol::valid_thread(&t)))
        }
        "C" => {
            let (max, t): (i64, String) = (w[1].parse().unwrap(), text(w[2]));
            format!("{}\t{}", hex(hand::clip_bytes(&t, max).bytes()), hex(sol::clip_bytes(&t, max).bytes()))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// a title of exactly `n` bytes: words of Hangul and ASCII separated by single / double spaces, tabs, LF and U+3000
fn title(n: usize, seed: u64) -> String {
    let mut s = seed;
    let words = ["세션", "가져오기", "tail", "import", "제목을", "한 줄로", "Codex", "대화", "요약", "line"];
    let gaps = [" ", "  ", "\t", "\n", "\u{3000}", " "];
    let mut t = String::new();
    while t.len() < n {
        t.push_str(words[(xs(&mut s) % words.len() as u64) as usize]);
        t.push_str(gaps[(xs(&mut s) % gaps.len() as u64) as usize]);
    }
    while t.len() > n { t.pop(); }
    while t.len() < n { t.push('x'); }
    t
}

// an `n`-byte text whose bytes `max-1 .. max+k` hold a `k`-byte char (`한` or `😀`) so the cut lands inside it
fn cut_text(n: usize, max: usize, astral: bool) -> String {
    let ch = if astral { "😀" } else { "한" };
    let mut t = "a".repeat(max - 1);
    t.push_str(ch);
    while t.len() < n { t.push_str("가"); }
    while t.len() > n { t.pop(); }
    while t.len() < n { t.push('z'); }
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let calls: usize = if cell == "M" { 10_000 } else { 1_000_000 };
    let t200: &'static [String] = Box::leak(vec![title(200, 0x9E3779B97F4A7C15), title(200, 0x2545F4914F6CDD1D)].into_boxed_slice());
    let t4k: &'static [String] = Box::leak(vec![title(4096, 0x9E3779B97F4A7C15), title(4096, 0x2545F4914F6CDD1D)].into_boxed_slice());
    let c64: &'static [String] = Box::leak(vec![cut_text(200, 64, false), cut_text(200, 64, true)].into_boxed_slice());
    let c4k: &'static [String] = Box::leak(vec![cut_text(4096, 4000, false), cut_text(4096, 4000, true)].into_boxed_slice());
    type F = Box<dyn Fn() -> u64>;
    let one = |ts: &'static [String], pruv: bool| -> F {
        Box::new(move || (0..calls).map(|r| {
            let t = black_box(&ts[r % 2]);
            if pruv { sol::one_line(t, 120).bytes().len() as u64 } else { hand::one_line(t, 120).bytes().len() as u64 }
        }).sum())
    };
    let clip = |ts: &'static [String], max: i64, pruv: bool| -> F {
        Box::new(move || (0..calls).map(|r| {
            let t = black_box(&ts[r % 2]);
            if pruv { sol::clip_bytes(t, max).bytes().len() as u64 } else { hand::clip_bytes(t, max).bytes().len() as u64 }
        }).sum())
    };
    let lanes: Vec<(&str, F)> = vec![
        ("one200_hand", one(t200, false)), ("one200_pruv", one(t200, true)),
        ("one4k_hand", one(t4k, false)), ("one4k_pruv", one(t4k, true)),
        ("clip64_hand", clip(c64, 64, false)), ("clip64_pruv", clip(c64, 64, true)),
        ("clip4k_hand", clip(c4k, 4000, false)), ("clip4k_pruv", clip(c4k, 4000, true)),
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
