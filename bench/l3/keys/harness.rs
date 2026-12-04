#![allow(dead_code, unused_imports)]
// LMAP-G harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. The two modules have the same item names, so every
// helper is written once as a macro and expanded per module.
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

fn unhex(s: &str) -> String {
    if s == "-" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

macro_rules! side {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::$m as m;
            use m::*;
            pub fn key(code: &str) -> String {
                match secure_key(code) { None => "none".into(), Some(k) => format!("{} {}", k.vk, k.extended as i64) }
            }
            pub fn record(w: &str) -> Record {
                match w { "m" => Record::Missing, "u" => Record::Unreadable, _ => Record::Pid(w[1..].parse().unwrap()) }
            }
            pub fn seen(i: i64) -> Seen { [Seen::Absent, Seen::Received, Seen::Busy, Seen::Cancelled, Seen::Other][i as usize] }
            fn reason(d: Decision) -> &'static str {
                match d {
                    Decision::Wait => "wait", Decision::Cancelled => "cancelled", Decision::Gone => "gone",
                    Decision::RecordChanged => "changed", Decision::NoDelivery => "nodelivery", Decision::Timeout => "timeout",
                }
            }
            // w: Q start startGone t0 n (now rec seen gone recheck)*
            pub fn quit(w: &[&str]) -> String {
                let n = |i: usize| w[i].parse::<i64>().unwrap();
                let Some(pid) = start_pid(record(w[1]), n(2) != 0) else { return "0 x0:norecord".into() };
                let (t0, count) = (n(3), n(4) as usize);
                let (mut grace, mut delivered) = (None, false);
                for i in 0..count {
                    let b = 5 + 5 * i;
                    let t = quit_tick(pid, t0, grace, delivered, n(b), record(w[b + 1]), seen(n(b + 2)), n(b + 3) != 0, record(w[b + 4]));
                    if let Some(code) = exit_code(t.decision) { return format!("{i} x{code}:{}", reason(t.decision)); }
                    grace = t.grace_start;
                    delivered = t.delivered;
                }
                format!("{count} wait")
            }
        }
    };
}
side!(h, hand);
side!(s, sol);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "K" => { let x = unhex(w[1]); format!("{}|{}", h::key(&x), s::key(&x)) }
        "Q" => format!("{}|{}", h::quit(&w), s::quit(&w)),
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf inputs: key codes (single names, ranges, near misses) and tick streams.
const CODES: [&str; 16] = ["Enter", "KeyA", "OSRight", "Digit7", "Numpad3", "F12", "F24", "F25", "ArrowLeft", "KeyAA",
    "toString", "AudioVolumeUp", "Space", "Numpad", "F1", "Slash"];

fn xs(n: usize) -> Vec<u64> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s }).collect()
}

macro_rules! lanes {
    ($m:ident, $r:expr) => {{
        use $m::*;
        let r: &Vec<u64> = $r;
        let keys = move || -> u64 { r.iter().map(|&x| {
            secure_key(black_box(CODES[(x % 16) as usize])).map_or(1, |k| k.vk as u64 + k.extended as u64) }).sum() };
        let ticks = move || -> u64 {
            let (mut grace, mut delivered, mut now, mut sum) = (None, false, 1_000_000i64, 0u64);
            for &x in r.iter() {
                now += 500 + (x % 700) as i64;
                let rec = [Record::Pid(42), Record::Pid(42), Record::Pid(42), Record::Missing, Record::Unreadable, Record::Pid(43)][((x >> 8) % 6) as usize];
                let seen = [Seen::Absent, Seen::Absent, Seen::Absent, Seen::Received, Seen::Busy, Seen::Other][((x >> 16) % 6) as usize];
                let t = quit_tick(black_box(42), black_box(1_000_000), black_box(grace), black_box(delivered), black_box(now),
                    black_box(rec), black_box(seen), black_box(x & 0xffff == 0), black_box(rec));
                match exit_code(t.decision) {
                    Some(c) => { sum += c as u64 + 1; grace = None; delivered = false; now = 1_000_000; }
                    None => { grace = t.grace_start; delivered = t.delivered; sum += grace.is_some() as u64; }
                }
            }
            sum
        };
        (keys, ticks)
    }};
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let r = xs(n);
    let (hk, ht) = lanes!(hand, &r);
    let (sk, st) = lanes!(sol, &r);
    let lanes: [(&str, &dyn Fn() -> u64); 4] = [("keys_hand", &hk), ("keys_pruv", &sk), ("quit_hand", &ht), ("quit_pruv", &st)];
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
