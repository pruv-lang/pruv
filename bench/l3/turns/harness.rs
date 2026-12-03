#![allow(dead_code, unused_imports)]
// LMAP-M harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@.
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

// The Pruv card list: `Vec<sol::Card>` on rs/rust, the owned element buffer on rs/llvm (filled in by run.py).
@CARDS@

fn unhex(s: &str) -> String {
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hexarg(w: &[&str], i: usize) -> String { if w[i] == "-" { String::new() } else { unhex(w[i]) } }
fn nums(s: &str) -> Vec<i64> { if s == "-" { vec![] } else { s.split(',').map(|x| x.parse().unwrap()).collect() } }
fn opt(s: &str) -> Option<i64> { if s == "-" { None } else { Some(s.parse().unwrap()) } }

fn out_hand(o: hand::Outcome) -> &'static str {
    use hand::Outcome::*;
    match o { Running => "running", Done => "ok", NoResult => "no-result", Failed => "failed", Declined => "declined" }
}
fn out_sol(o: sol::Outcome) -> &'static str {
    use sol::Outcome::*;
    match o { Running => "running", Done => "ok", NoResult => "no-result", Failed => "failed", Declined => "declined" }
}

// A kind status exit exempt           (strings hex, "-" empty; exit "-" missing)
// S ap at ah as bp bt bh bs           (flags 0/1, strings hex)
// D mode t                            (t "-" missing)
// L wait
// B w h limit xs ys ws hs             (comma lists, "-" no cards)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "A" => {
            let (kind, status, exit, ex) = (hexarg(&w, 1), hexarg(&w, 2), opt(w[3]), w[4] == "1");
            format!("{}|{}", out_hand(hand::activity_outcome(&kind, &status, exit, ex)),
                out_sol(sol::activity_outcome(&kind, &status, exit, ex)))
        }
        "S" => {
            let (ap, at, ah, as_) = (w[1] == "1", hexarg(&w, 2), w[3] == "1", hexarg(&w, 4));
            let (bp, bt, bh, bs) = (w[5] == "1", hexarg(&w, 6), w[7] == "1", hexarg(&w, 8));
            format!("{}|{}", hand::same_send_cancel_target(ap, &at, ah, &as_, bp, &bt, bh, &bs) as u8,
                sol::same_send_cancel_target(ap, &at, ah, &as_, bp, &bt, bh, &bs) as u8)
        }
        "D" => {
            let (mode, t) = (hexarg(&w, 1), opt(w[2]));
            format!("{}|{}", hand::delegation_long_seconds(&mode, t.is_some(), t.unwrap_or(0)),
                sol::delegation_long_seconds(&mode, t.is_some(), t.unwrap_or(0)))
        }
        "L" => format!("{}|{}", hand::limit_for(w[1] == "1"), sol::limit_for(w[1] == "1")),
        "B" => {
            let (bw, bh, limit): (i64, i64, i64) = (w[1].parse().unwrap(), w[2].parse().unwrap(), w[3].parse().unwrap());
            let (xs, ys, ws, hs) = (nums(w[4]), nums(w[5]), nums(w[6]), nums(w[7]));
            let hc: Vec<hand::Card> = (0..xs.len()).map(|i| hand::Card { x: xs[i], y: ys[i], w: ws[i], h: hs[i] }).collect();
            let sc = sol_cards(&(0..xs.len()).map(|i| [xs[i], ys[i], ws[i], hs[i]]).collect::<Vec<_>>());
            let a = hand::free_board_spot(&hc, bw, bh, limit);
            let b = sol::free_board_spot(&sc, bw, bh, limit);
            format!("{},{}|{},{}", a.x, a.y, b.x, b.y)
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

struct Act { kind: &'static str, status: &'static str, exit: Option<i64>, ex: bool }

fn acts(n: usize) -> Vec<Act> {
    const K: [&str; 4] = ["command", "command", "file", "search"];
    const S: [&str; 4] = ["completed", "running", "failed", "declined"];
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        let r = xs(&mut s);
        Act { kind: K[r as usize % 4], status: S[(r >> 4) as usize % 4],
            exit: if r & 0x300 == 0 { None } else { Some(((r >> 12) % 3) as i64) }, ex: r & 0x4000 != 0 }
    }).collect()
}

// n cards of 100x100 tiled ten to a row with a 16 px gap; the new 100x100 card scans the last row (full) and lands below.
fn board(n: usize) -> (Vec<hand::Card>, SolCards) {
    let mut h = Vec::with_capacity(n);
    let mut s = Vec::with_capacity(n);
    for i in 0..n as i64 {
        let (x, y) = (16 + (i % 10) * 116, 16 + (i / 10) * 116);
        h.push(hand::Card { x, y, w: 100, h: 100 });
        s.push([x, y, 100, 100]);
    }
    (h, sol_cards(&s))
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let a = acts(n);
    let (bh, bs) = board(n);
    let lanes: [(&str, &dyn Fn() -> u64); 4] = [
        ("outcome_hand", &|| a.iter().map(|x| hand::activity_outcome(black_box(x.kind), x.status, x.exit, x.ex) as u64).sum()),
        ("outcome_pruv", &|| a.iter().map(|x| sol::activity_outcome(black_box(x.kind), x.status, x.exit, x.ex) as u64).sum()),
        ("board_hand", &|| { let p = hand::free_board_spot(black_box(&bh), 100, 100, 1200); (p.x + p.y) as u64 }),
        ("board_pruv", &|| { let p = sol::free_board_spot(black_box(&bs), 100, 100, 1200); (p.x + p.y) as u64 }),
    ];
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
