#![allow(dead_code, unused_imports)]
// LMAP-CI harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M = 100 requests x1000, L = 100,000 requests). The compiled Pruv module and hand Rust are the SOL / HAND path
// slots. Every entry takes bool / i64 / `str` and returns bool, printed 0 / 1. Texts are hex of UTF-8 (`-` empty).
// Case lines: R <kind is string> <kind> <refresh true> | G <kind is string> <kind> <seen code> |
// F <kind> <settings assistant> <run as> <execution approval>.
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

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn b(x: bool) -> u8 { x as u8 }
fn flag(w: &str) -> bool { w == "1" }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "R" => {
            let (s, k, r) = (flag(w[1]), unhex(w[2]), flag(w[3]));
            (hand::request_raised_to_change(s, &k, r), sol::request_raised_to_change(s, &k, r))
        }
        "G" => {
            let (s, k, c) = (flag(w[1]), unhex(w[2]), w[3].parse::<i64>().unwrap());
            (hand::changes_raised_to_change(s, &k, c), sol::changes_raised_to_change(s, &k, c))
        }
        "F" => {
            let (k, sa, ra, e) = (unhex(w[1]), flag(w[2]), flag(w[3]), unhex(w[4]));
            (hand::raise_to_full_allowed(&k, sa, ra, &e), sol::raise_to_full_allowed(&k, sa, ra, &e))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{}\t{}", b(h), b(p))
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// request kinds: the matched kinds, near misses (one byte off, short, long, case), other request kinds
const KINDS: [&str; 16] = ["skills-list", "read-github", "skills-lisT", "read-githuB", "skills-lis", "read-githubs",
    "Skills-list", "skills_list", "read_github", "status", "send", "sessions-list", "read-github-pr", "", "skills-list ",
    "결과-list"];
// approval kinds: the two allowed, the other union members and near misses
const AKINDS: [&str; 12] = ["command", "file-change", "question", "elicitation", "browser-origin", "browser-handoff",
    "browser-action", "mcp-tool", "app-action", "commanD", "file-changes", "comman"];
const MODES: [&str; 6] = ["ask", "workspace", "full", "ful", "fulL", "full "];

struct Req { s: bool, k: String, r: bool, c: i64 }
struct Ap { k: String, sa: bool, ra: bool, e: String }

fn perf_reqs(count: usize) -> Vec<Req> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..count).map(|_| {
        let r = xs(&mut s);
        Req { s: r % 8 != 0, k: KINDS[((r >> 8) % KINDS.len() as u64) as usize].to_string(), r: (r >> 16) % 2 == 0,
              c: ((r >> 20) % 4) as i64 }
    }).collect()
}

fn perf_aps(count: usize) -> Vec<Ap> {
    let mut s: u64 = 0xD1B54A32D192ED03;
    (0..count).map(|_| {
        let r = xs(&mut s);
        Ap { k: AKINDS[(r % AKINDS.len() as u64) as usize].to_string(), sa: (r >> 8) % 4 == 0, ra: (r >> 12) % 4 == 0,
             e: MODES[((r >> 16) % MODES.len() as u64) as usize].to_string() }
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (count, reps) = if cell == "M" { (100usize, 1000usize) } else { (100_000usize, 1usize) };
    let reqs = perf_reqs(count);
    let aps = perf_aps(count);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("refresh_hand", Box::new(|| (0..reps).map(|_| reqs.iter().map(|q| hand::request_raised_to_change(black_box(q.s), black_box(&q.k), black_box(q.r)) as u64).sum::<u64>()).sum())),
        ("refresh_pruv", Box::new(|| (0..reps).map(|_| reqs.iter().map(|q| sol::request_raised_to_change(black_box(q.s), black_box(&q.k), black_box(q.r)) as u64).sum::<u64>()).sum())),
        ("seen_hand", Box::new(|| (0..reps).map(|_| reqs.iter().map(|q| hand::changes_raised_to_change(black_box(q.s), black_box(&q.k), black_box(q.c)) as u64).sum::<u64>()).sum())),
        ("seen_pruv", Box::new(|| (0..reps).map(|_| reqs.iter().map(|q| sol::changes_raised_to_change(black_box(q.s), black_box(&q.k), black_box(q.c)) as u64).sum::<u64>()).sum())),
        ("full_hand", Box::new(|| (0..reps).map(|_| aps.iter().map(|a| hand::raise_to_full_allowed(black_box(&a.k), black_box(a.sa), black_box(a.ra), black_box(&a.e)) as u64).sum::<u64>()).sum())),
        ("full_pruv", Box::new(|| (0..reps).map(|_| aps.iter().map(|a| sol::raise_to_full_allowed(black_box(&a.k), black_box(a.sa), black_box(a.ra), black_box(&a.e)) as u64).sum::<u64>()).sum())),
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
