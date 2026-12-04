#![allow(dead_code, unused_imports)]
// LMAP-CO harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Bytes come hex-encoded (empty = "-").
//   P w h kind max data  -> "0" (null) or "step;IHDR chunk;raw rows;IEND chunk" (each lane uses its own png_chunk)
//   S w h kind max       -> "0" or the IHDR chunk of (w / step, h / step)
//   K tag body           -> the chunk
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

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" { return Vec::new(); }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

fn tohex(b: &[u8]) -> String {
    if b.is_empty() { return "-".into(); }
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

// An owned Pruv byte-array result: Vec<u8> on rs/rust; run.py adds the rs/llvm impl when the bindings use another type.
trait Out { fn bytes(&self) -> &[u8]; }
impl Out for Vec<u8> { fn bytes(&self) -> &[u8] { self } }
@OUTIMPL@

macro_rules! show {
    ($m:ident, $n:ident) => {
        pub mod $n {
            use super::super::$m as m;
            use super::super::{tohex, Out};
            pub fn p(w: i64, h: i64, kind: i64, max: i64, data: &[u8]) -> String {
                let step = m::png_step(w, h, kind, max);
                if step == 0 { return "0".into(); }
                let ihdr = m::png_ihdr(w / step, h / step, kind);
                let raw = m::png_raw(w, h, kind, data, step);
                format!("{};{};{};{}", step, tohex(m::png_chunk("IHDR", ihdr.bytes()).bytes()), tohex(raw.bytes()),
                        tohex(m::png_chunk("IEND", &[]).bytes()))
            }
            pub fn s(w: i64, h: i64, kind: i64, max: i64) -> String {
                let step = m::png_step(w, h, kind, max);
                if step == 0 { return "0".into(); }
                let ihdr = m::png_ihdr(w / step, h / step, kind);
                tohex(m::png_chunk("IHDR", ihdr.bytes()).bytes())
            }
            pub fn k(tag: &str, body: &[u8]) -> String { tohex(m::png_chunk(tag, body).bytes()) }
        }
    };
}
mod show {
    show!(hand, hand);
    show!(sol, sol);
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let n = |k: usize| -> i64 { w[k].parse().unwrap() };
    match w[0] {
        "P" => {
            let d = unhex(w[5]);
            format!("{}|{}", show::hand::p(n(1), n(2), n(3), n(4), &d), show::sol::p(n(1), n(2), n(3), n(4), &d))
        }
        "S" => format!("{}|{}", show::hand::s(n(1), n(2), n(3), n(4)), show::sol::s(n(1), n(2), n(3), n(4))),
        "K" => { let b = unhex(w[2]); format!("{}|{}", show::hand::k(w[1], &b), show::sol::k(w[1], &b)) }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time<F: FnMut() -> u64>(name: &str, n: usize, rounds: usize, mut f: F) {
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
    println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
}

fn noise(len: usize, seed: u32) -> Vec<u8> {
    let mut s = seed;
    (0..len).map(|_| { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s & 255) as u8 }).collect()
}

// cell: raw<side> (side x side pixels; kinds 1..3, steps 1 and 3) or chunk<bytes> (one IDAT chunk of that body).
fn perf(rounds: usize, cell: &str) {
    if let Some(side) = cell.strip_prefix("raw") {
        let side: i64 = side.parse().unwrap();
        for kind in 1..=3i64 {
            let len = match kind { 1 => side * ((side + 7) >> 3), 2 => side * side * 3, _ => side * side * 4 };
            let data = noise(len as usize, 12345);
            for step in [1i64, 3] {
                let tag = format!("raw_k{kind}_s{step}");
                time(&format!("{tag}_hand"), side as usize, rounds, || {
                    let o = hand::png_raw(side, side, kind, black_box(&data), step); o.bytes()[o.bytes().len() / 2] as u64 + o.bytes().len() as u64
                });
                time(&format!("{tag}_pruv"), side as usize, rounds, || {
                    let o = sol::png_raw(side, side, kind, black_box(&data), step); o.bytes()[o.bytes().len() / 2] as u64 + o.bytes().len() as u64
                });
            }
        }
    } else if let Some(n) = cell.strip_prefix("chunk") {
        let n: usize = n.parse().unwrap();
        let body = noise(n, 777);
        time("chunk_hand", n, rounds, || { let o = hand::png_chunk("IDAT", black_box(&body)); o.bytes()[o.bytes().len() - 1] as u64 + o.bytes().len() as u64 });
        time("chunk_pruv", n, rounds, || { let o = sol::png_chunk("IDAT", black_box(&body)); o.bytes()[o.bytes().len() - 1] as u64 + o.bytes().len() as u64 });
    } else {
        panic!("bad perf cell {cell}");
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
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
