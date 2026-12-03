#![allow(dead_code, unused_imports)]
// LMAP-N harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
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

fn unhex(s: &str) -> String {
    if s == "-" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn b(x: bool) -> &'static str { if x { "1" } else { "0" } }

// T status | U ts cf tsFailed cfFailed tunnel | P state-hex | K kind-hex
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "T" => {
            let s: i64 = w[1].parse().unwrap();
            format!("{}|{}", b(hand::transient_http_status(s)), b(sol::transient_http_status(s)))
        }
        "U" => {
            let f: Vec<bool> = w[1..5].iter().map(|x| *x == "1").collect();
            let t: i64 = w[5].parse().unwrap();
            format!("{}|{}", b(hand::usable_test(f[0], f[1], f[2], f[3], t)), b(sol::usable_test(f[0], f[1], f[2], f[3], t)))
        }
        "P" => {
            let s = unhex(w[1]);
            format!("{}|{}", hand::prepared_test(&s), sol::prepared_test(&s))
        }
        "K" => {
            let s = unhex(w[1]);
            format!("{}|{}", hand::kind_test(&s), sol::kind_test(&s))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// Request kinds as a remote door sees them: mostly change kinds, a third view kinds, a few read-marks and misses.
const KINDS: [&str; 16] = ["send", "snapshot", "set-workspace", "list-prepared", "mark-seen", "session-children",
    "import-card-folder", "transfer-inspect", "engine-install", "migrate-history", "mark-all-seen", "settings-write",
    "unknown-kind", "skills-list", "retry-save", "check-engine"];
const STATES: [&str; 8] = ["prepared", "accepted", "running", "completed", "persist-pending", "unknown", "discarded", "held"];

fn picks(n: usize, words: &[&str], seed: u64) -> Vec<String> {
    let mut s = seed;
    (0..n).map(|_| words[(xs(&mut s) % words.len() as u64) as usize].to_string()).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let kinds = picks(n, &KINDS, 0x9E3779B97F4A7C15);
    let states = picks(n, &STATES, 0x2545F4914F6CDD1D);
    let statuses: Vec<i64> = { let mut s = 0x1234_5678_9abc_def1u64; (0..n).map(|_| 400 + (xs(&mut s) % 140) as i64).collect() };
    let lanes: [(&str, &dyn Fn() -> u64); 6] = [
        ("kind_hand", &|| kinds.iter().map(|k| hand::kind_test(black_box(k)) as u64).sum()),
        ("kind_pruv", &|| kinds.iter().map(|k| sol::kind_test(black_box(k)) as u64).sum()),
        ("prepared_hand", &|| states.iter().map(|k| hand::prepared_test(black_box(k)) as u64).sum()),
        ("prepared_pruv", &|| states.iter().map(|k| sol::prepared_test(black_box(k)) as u64).sum()),
        ("reach_hand", &|| statuses.iter().map(|&s| hand::transient_http_status(black_box(s)) as u64
            + hand::usable_test(s & 1 == 0, s & 2 == 0, s & 4 == 0, s & 8 == 0, s & 16) as u64).sum()),
        ("reach_pruv", &|| statuses.iter().map(|&s| sol::transient_http_status(black_box(s)) as u64
            + sol::usable_test(s & 1 == 0, s & 2 == 0, s & 4 == 0, s & 8 == 0, s & 16) as u64).sum()),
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
