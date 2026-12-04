#![allow(dead_code, unused_imports)]
// LMAP-DM harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <entries>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Case lines (texts are `x<hex of UTF-8>`):
//   S via root_via rr                       sent_remotely   -> T / F
//   X op cand port via root_via rr          call_extras     -> bit word
//   W n (removed out_of_root copy within x<dir>)*n   pick_worktree   -> index / -1
//   D n (within x<path>)*n                  deepest_project -> index / -1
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

fn unhex(w: &str) -> String {
    assert!(w.starts_with('x'), "{w}");
    let h = &w[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn tf(b: bool) -> &'static str { if b { "T" } else { "F" } }
fn num(w: &str) -> i64 { w.parse().unwrap() }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "S" => {
            let (a, b, c) = (num(w[1]), num(w[2]), num(w[3]));
            format!("{}|{}", tf(hand::sent_remotely(a, b, c)), tf(sol::sent_remotely(a, b, c)))
        }
        "X" => {
            let v: Vec<i64> = w[1..7].iter().map(|x| num(x)).collect();
            format!("{}|{}", hand::call_extras(v[0], v[1], v[2], v[3], v[4], v[5]),
                sol::call_extras(v[0], v[1], v[2], v[3], v[4], v[5]))
        }
        "W" => {
            let n: usize = w[1].parse().unwrap();
            let (mut r, mut o, mut c, mut wi, mut d) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for k in 0..n {
                r.push(num(w[2 + 5 * k])); o.push(num(w[3 + 5 * k])); c.push(num(w[4 + 5 * k]));
                wi.push(num(w[5 + 5 * k])); d.push(unhex(w[6 + 5 * k]));
            }
            format!("{}|{}", hand::pick_worktree(&r, &o, &c, &wi, &d), sol::pick_worktree(&r, &o, &c, &wi, &d))
        }
        "D" => {
            let n: usize = w[1].parse().unwrap();
            let (mut wi, mut p) = (Vec::new(), Vec::new());
            for k in 0..n { wi.push(num(w[2 + 2 * k])); p.push(unhex(w[3 + 2 * k])); }
            format!("{}|{}", hand::deepest_project(&wi, &p), sol::deepest_project(&wi, &p))
        }
        _ => panic!("case kind {}", w[0]),
    }
}

// Deterministic perf input: n paths of 2-8 segments mixing ASCII, Hangul and emoji; flags about 3/4 qualifying.
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
const SEG: [&str; 10] = ["Users", "spica", "Projects", "프로젝트", "작업", "lair", "src-😀", "a.b", "데이터_폴더", "x"];

fn path(s: &mut u64) -> String {
    let mut t = String::new();
    for _ in 0..2 + pick(s, 7) { t.push('/'); t.push_str(SEG[pick(s, SEG.len())]); }
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time(name: &str, n: usize, rounds: usize, f: &dyn Fn() -> u64) {
    black_box(f());
    let mut times = Vec::new();
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let mut sum = 0;
    for _ in 0..rounds {
        let t0 = Instant::now();
        sum = black_box(f());
        times.push(t0.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
    let m = median(times);
    println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
}

// One round = enough calls for about 10^6 entries visited (n entries per call); `extras` = 10^6 call_extras calls.
fn perf(rounds: usize, n: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let dirs: Vec<String> = (0..n).map(|_| path(&mut s)).collect();
    let flag = |s: &mut u64, one_in: usize| -> Vec<i64> { (0..n).map(|_| (pick(s, one_in) == 0) as i64).collect() };
    let (r, o, c) = (flag(&mut s, 12), flag(&mut s, 12), flag(&mut s, 12));
    let wi: Vec<i64> = (0..n).map(|_| (pick(&mut s, 8) != 0) as i64).collect();
    let calls = (1_000_000 / n).max(1);
    let (r, o, c, wi, d) = (&r, &o, &c, &wi, &dirs);
    time("pick_hand", n, rounds, &|| (0..calls).map(|_| hand::pick_worktree(black_box(r), o, c, wi, d) as u64).sum());
    time("pick_pruv", n, rounds, &|| (0..calls).map(|_| sol::pick_worktree(black_box(r), o, c, wi, d) as u64).sum());
    time("deep_hand", n, rounds, &|| (0..calls).map(|_| hand::deepest_project(black_box(wi), d) as u64).sum());
    time("deep_pruv", n, rounds, &|| (0..calls).map(|_| sol::deepest_project(black_box(wi), d) as u64).sum());
    if n == 1000 {
        let ex = |f: fn(i64, i64, i64, i64, i64, i64) -> i64| -> u64 {
            (0..1_000_000i64).map(|k| f(black_box(k % 3), k & 1, (k >> 1) & 1, (k >> 2) % 4, 1 + ((k >> 4) & 1), (k >> 5) & 1) as u64).sum()
        };
        time("extras_hand", n, rounds, &|| ex(hand::call_extras));
        time("extras_pruv", n, rounds, &|| ex(sol::call_extras));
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
        _ => panic!("usage: cases <file> | perf <rounds> <entries>"),
    }
}
