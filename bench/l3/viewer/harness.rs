#![allow(dead_code, unused_imports)]
// LMAP-O harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv viewer module is @SOL@, the clock module @CLOCK@ (a `wait` stub on rs/llvm, LG-25); the hand Rust
// is @HAND@ and @HANDCLOCK@.
#[path = "@SOL@"] mod sol;
#[path = "@CLOCK@"] mod clk;
#[path = "@HAND@"] mod hand;
#[path = "@HANDCLOCK@"] mod handclk;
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

fn nums(w: &[&str]) -> Vec<i64> { w.iter().map(|x| x.parse().unwrap()).collect() }
fn four(rc: i64, out: &[i64]) -> String {
    if rc < 0 { return "bad".into(); }
    out.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")
}
fn text(s: String) -> String { if s.is_empty() { "bad".into() } else { s } }

// V f0..f8    capOf owed holds behind of one viewer (README.md has the field order)
// B f0..f17   better(a, b)
// F ms        format(ms), ms already floored by run.py
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "V" => {
            let f = nums(&w[1..]);
            let (mut oh, mut op) = ([0i64; 4], [0i64; 4]);
            let rh = hand::viewer_test(&f, &mut oh);
            let rp = sol::viewer_test(&f, &mut op);
            format!("{}|{}", four(rh, &oh), four(rp, &op))
        }
        "B" => {
            let f = nums(&w[1..]);
            let show = |r: i64| if r < 0 { "bad".to_string() } else { r.to_string() };
            format!("{}|{}", show(hand::better_test(&f)), show(sol::better_test(&f)))
        }
        "F" => {
            let ms: i64 = w[1].parse().unwrap();
            format!("{}|{}", text(handclk::format_test(ms)), text(clk::format_test(ms)))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// n viewers, 9 fields each, around the 256 KiB boundary; times near each other so every `better` branch is taken.
fn viewer_inputs(n: usize) -> Vec<i64> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut f = Vec::with_capacity(9 * n + 9);
    for _ in 0..n + 1 {
        let r = xs(&mut s);
        let unacked = (r >> 20) as i64 % 600_000;
        let snapshot = (r >> 40) as i64 % (unacked + 1);
        f.extend_from_slice(&[(r % 3) as i64, ((r >> 2) & 1) as i64, ((r >> 3) & 1) as i64, ((r >> 4) & 1) as i64,
            (r >> 5) as i64 % 600_000, unacked, snapshot, 1_700_000_000_000 + ((r >> 8) % 4) as i64, 1_700_000_000_000 + ((r >> 11) % 4) as i64]);
    }
    f
}

fn ms_inputs(n: usize) -> Vec<i64> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    (0..n).map(|_| (xs(&mut s) % 3_600_000) as i64).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize, clock: bool) {
    let f = viewer_inputs(n);
    let ms = ms_inputs(n);
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("viewer_hand", Box::new(|| { let mut o = [0i64; 4]; let mut t = 0u64;
            for i in 0..n { t += hand::viewer_test(black_box(&f[9 * i..9 * i + 9]), &mut o) as u64 + o.iter().sum::<i64>() as u64; } t })),
        ("viewer_pruv", Box::new(|| { let mut o = [0i64; 4]; let mut t = 0u64;
            for i in 0..n { t += sol::viewer_test(black_box(&f[9 * i..9 * i + 9]), &mut o) as u64 + o.iter().sum::<i64>() as u64; } t })),
        ("better_hand", Box::new(|| (0..n).map(|i| hand::better_test(black_box(&f[9 * i..9 * i + 18])) as u64).sum())),
        ("better_pruv", Box::new(|| (0..n).map(|i| sol::better_test(black_box(&f[9 * i..9 * i + 18])) as u64).sum())),
    ];
    if clock {
        lanes.push(("format_hand", Box::new(|| ms.iter().map(|&m| handclk::format_test(black_box(m)).len() as u64).sum())));
        lanes.push(("format_pruv", Box::new(|| ms.iter().map(|&m| clk::format_test(black_box(m)).len() as u64).sum())));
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args.get(4).map(|s| s == "clock").unwrap_or(false)),
        _ => panic!("usage: cases <file> | perf <rounds> <n> [clock]"),
    }
}
