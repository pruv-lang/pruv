#![allow(dead_code, unused_imports)]
// LMAP-AL harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Bytes come hex-encoded (empty = "-"); pixels come from
// the xorshift32 source shared with judge.mjs.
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

// An owned Pruv byte-array result: Vec<u8> on rs/rust; run.py adds the rs/llvm impl when the bindings use another type.
trait Out { fn bytes(&self) -> &[u8]; }
impl Out for Vec<u8> { fn bytes(&self) -> &[u8] { self } }
@OUTIMPL@

// The pixel source of judge.mjs.
fn pixels(w: i64, h: i64, pat: i64, seed: u32) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    let mut s: u32 = if seed == 0 { 1 } else { seed };
    let mut next = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s };
    for i in 0..(w * h) {
        let x = i % w;
        let y = i / w;
        for c in 0..4i64 {
            let v: u32 = match pat {
                0 => next() & 255,
                1 => 255,
                2 => 0,
                3 => if c == 3 { 255 } else { (((x + y) & 1) * 255) as u32 },
                4 => 127 + (next() & 1),
                _ => ((i * 7 + c * 31) & 255) as u32,
            };
            out[(i * 4 + c) as usize] = v as u8;
        }
    }
    out
}

fn digest(b: &[u8]) -> String {
    let mut h: u32 = 0x811c9dc5;
    for &x in b { h = (h ^ x as u32).wrapping_mul(16777619); }
    format!("{} {:x}", b.len(), h)
}

macro_rules! show {
    ($m:ident, $n:ident) => {
        pub mod $n {
            use super::super::$m as m;
            use super::super::{digest, pixels, Out};
            pub fn konst() -> String { m::image_long_side().to_string() }
            pub fn jpeg(b: &[u8]) -> String { (if m::is_jpeg(b) { "1" } else { "0" }).into() }
            pub fn orient(b: &[u8]) -> String { m::read_orientation(b).to_string() }
            pub fn tiff(b: &[u8], tiff: i64, end: i64) -> String { m::orientation_from_tiff(b, tiff, end).to_string() }
            pub fn shrink(src: &[u8], w: i64, h: i64, ow: i64, oh: i64) -> String {
                digest(m::box_shrink(src, w, h, ow, oh).bytes())
            }
            pub fn apply(px: Vec<u8>, w: i64, h: i64, o: i64) -> String {
                let (ow, oh) = (m::oriented_width(w, h, o), m::oriented_height(w, h, o));
                format!("{} {} {}", ow, oh, digest(m::apply_orientation(px, w, h, o).bytes()))
            }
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
        "C" => format!("{}|{}", show::hand::konst(), show::sol::konst()),
        "J" => { let b = unhex(w[1]); format!("{}|{}", show::hand::jpeg(&b), show::sol::jpeg(&b)) }
        "O" => { let b = unhex(w[1]); format!("{}|{}", show::hand::orient(&b), show::sol::orient(&b)) }
        "T" => {
            let b = unhex(w[1]);
            format!("{}|{}", show::hand::tiff(&b, n(2), n(3)), show::sol::tiff(&b, n(2), n(3)))
        }
        "B" => {
            // B w h ow oh pat seed
            let src = pixels(n(1), n(2), n(5), n(6) as u32);
            format!("{}|{}", show::hand::shrink(&src, n(1), n(2), n(3), n(4)), show::sol::shrink(&src, n(1), n(2), n(3), n(4)))
        }
        "A" => {
            // A w h o pat seed
            let px = pixels(n(1), n(2), n(4), n(5) as u32);
            format!("{}|{}", show::hand::apply(px.clone(), n(1), n(2), n(3)), show::sol::apply(px, n(1), n(2), n(3)))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
// n is the pixel count of the source image: a 4:3 picture of about n pixels. shrink halves each side (the
// IMAGE_LONG_SIDE path); orient<k> applies orientation k to the full picture (k = 1 is the move-through path).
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
    println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_px_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
        m as f64 / n as f64);
}

fn perf(rounds: usize, n: usize, only: Option<&str>) {
    let h = ((n as f64 * 3.0 / 4.0).sqrt().round() as i64).max(2);
    let w = ((n as i64) / h).max(2);
    let src = pixels(w, h, 0, 12345);
    let px = n.max(1);
    let want = |k: &str| only.map_or(true, |o| o == k);
    if want("shrink") {
        time("shrink_hand", px, rounds, || {
            let o = hand::box_shrink(black_box(&src), w, h, w / 2, h / 2); o.bytes()[o.bytes().len() / 2] as u64 + o.bytes().len() as u64
        });
        time("shrink_pruv", px, rounds, || {
            let o = sol::box_shrink(black_box(&src), w, h, w / 2, h / 2); o.bytes()[o.bytes().len() / 2] as u64 + o.bytes().len() as u64
        });
    }
    for k in 1..=8i64 {
        let tag = format!("orient{k}");
        if !want(&tag) { continue; }
        // Each round clones the source into the call (the clone is timed in both lanes alike). PRUV_FIRST=1 times the
        // Pruv lane first, to check that the lane order does not decide the ratio.
        let run_hand = || time(&format!("{tag}_hand"), px, rounds, || {
            let input = src.clone();
            let o = hand::apply_orientation(black_box(input), w, h, k); o.bytes()[4] as u64 + o.bytes().len() as u64
        });
        let run_pruv = || time(&format!("{tag}_pruv"), px, rounds, || {
            let input = src.clone();
            let o = sol::apply_orientation(black_box(input), w, h, k); o.bytes()[4] as u64 + o.bytes().len() as u64
        });
        if std::env::var("PRUV_FIRST").is_ok() { run_pruv(); run_hand(); } else { run_hand(); run_pruv(); }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args.get(4).map(|s| s.as_str())),
        _ => panic!("usage: cases <file> | perf <rounds> <n> [lane]"),
    }
}
