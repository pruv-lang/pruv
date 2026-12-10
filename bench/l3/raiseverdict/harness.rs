#![allow(dead_code, unused_imports)]
// LMAP-CI / LMAP-YZ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <entry>_<hand|pruv> <M|L>` times
// one lane in its own process (M = 100 requests x1000, L = 100,000 requests; median of 21 passes, allocations and peak
// heap of one pass). The compiled Pruv module and hand Rust are the SOL / HAND path slots; both have their own enums, so
// each lane maps the case codes. Case lines (packets live only here; texts are `=` + hex of UTF-8, `-` is None):
// R <kind> <refresh true> | G <kind> <seen code> | F <kind code> <settings assistant> <run as> <mode code>.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(l.size(), Relaxed) + l.size();
        PEAK.fetch_max(live, Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn opt_text(w: &str) -> Option<String> {
    if w == "-" { return None; }
    let h = &w[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    Some(String::from_utf8(b).unwrap())
}
fn flag(w: &str) -> bool { w == "1" }
fn code(w: &str) -> usize { w.parse().unwrap() }

// the enums of one lane, in declaration order
macro_rules! codes {
    ($m:ident, $name:ident) => {
        mod $name {
            use crate::$m::{ApprovalKind as K, ApprovalMode as M, Seen as S};
            pub const SEEN: [S; 4] = [S::Other, S::True, S::TrueText, S::One];
            pub const KINDS: [K; 10] = [K::Command, K::FileChange, K::Question, K::Elicitation, K::BrowserOrigin,
                K::BrowserHandoff, K::BrowserAction, K::McpTool, K::AppAction, K::Other];
            pub const MODES: [M; 4] = [M::Ask, M::Workspace, M::Full, M::Other];
        }
    };
}
codes!(hand, h_codes);
codes!(sol, s_codes);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "R" => {
            let (k, r) = (opt_text(w[1]), flag(w[2]));
            (hand::request_raised_to_change(k.as_deref(), r), sol::request_raised_to_change(&k, r))
        }
        "G" => {
            let (k, c) = (opt_text(w[1]), code(w[2]));
            (hand::changes_raised_to_change(k.as_deref(), h_codes::SEEN[c]), sol::changes_raised_to_change(&k, s_codes::SEEN[c]))
        }
        "F" => {
            let (k, sa, ra, e) = (code(w[1]), flag(w[2]), flag(w[3]), code(w[4]));
            (hand::raise_to_full_allowed(h_codes::KINDS[k], sa, ra, h_codes::MODES[e]),
             sol::raise_to_full_allowed(s_codes::KINDS[k], sa, ra, s_codes::MODES[e]))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{}\t{}", h as u8, p as u8)
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// request kinds: the matched kinds, near misses (one byte off, short, long, case), other request kinds
const REQ_KINDS: [&str; 16] = ["skills-list", "read-github", "skills-lisT", "read-githuB", "skills-lis", "read-githubs",
    "Skills-list", "skills_list", "read_github", "status", "send", "sessions-list", "read-github-pr", "", "skills-list ",
    "결과-list"];

struct Req { k: Option<String>, r: bool, c: usize }
struct Ap { k: usize, sa: bool, ra: bool, e: usize }

fn perf_reqs(count: usize) -> Vec<Req> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..count).map(|_| {
        let r = xs(&mut s);
        let k = REQ_KINDS[((r >> 8) % REQ_KINDS.len() as u64) as usize];
        Req { k: if r % 8 != 0 { Some(k.to_string()) } else { None }, r: (r >> 16) % 2 == 0, c: ((r >> 20) % 4) as usize }
    }).collect()
}

// approval kinds: every union member and Other; every mode and Other
fn perf_aps(count: usize) -> Vec<Ap> {
    let mut s: u64 = 0xD1B54A32D192ED03;
    (0..count).map(|_| {
        let r = xs(&mut s);
        Ap { k: (r % 10) as usize, sa: (r >> 8) % 4 == 0, ra: (r >> 12) % 4 == 0, e: ((r >> 16) % 4) as usize }
    }).collect()
}

// (median ns of 21 passes, allocations of one pass, peak heap above the inputs, checksum)
fn timed(pass: impl Fn() -> u64) -> (u128, usize, usize, u64) {
    black_box(pass());
    let (a0, live) = (ALLOCS.load(Relaxed), LIVE.load(Relaxed));
    PEAK.store(live, Relaxed);
    let sum = black_box(pass());
    let (allocs, peak) = (ALLOCS.load(Relaxed) - a0, PEAK.load(Relaxed) - live);
    let mut times = [0u128; 21];
    for t in times.iter_mut() {
        let start = Instant::now();
        black_box(pass());
        *t = start.elapsed().as_nanos();
    }
    times.sort();
    (times[10], allocs, peak, sum)
}

macro_rules! lane {
    ($name:ident, $codes:ident, $refresh:expr, $seen:expr, $full:expr) => {
        fn $name(entry: &str, count: usize, reps: usize) -> (u128, usize, usize, u64) {
            let reqs = perf_reqs(count);
            let aps = perf_aps(count);
            match entry {
                "refresh" => timed(|| (0..reps).map(|_| reqs.iter().map(|q| $refresh(black_box(&q.k), black_box(q.r)) as u64).sum::<u64>()).sum()),
                "seen" => timed(|| (0..reps).map(|_| reqs.iter().map(|q| $seen(black_box(&q.k), black_box($codes::SEEN[q.c])) as u64).sum::<u64>()).sum()),
                "full" => timed(|| (0..reps).map(|_| aps.iter().map(|a| $full(black_box($codes::KINDS[a.k]), black_box(a.sa), black_box(a.ra), black_box($codes::MODES[a.e])) as u64).sum::<u64>()).sum()),
                _ => panic!("bad entry"),
            }
        }
    };
}
lane!(on_hand, h_codes, |k: &Option<String>, r| hand::request_raised_to_change(k.as_deref(), r),
    |k: &Option<String>, s| hand::changes_raised_to_change(k.as_deref(), s), hand::raise_to_full_allowed);
lane!(on_pruv, s_codes, sol::request_raised_to_change, sol::changes_raised_to_change, sol::raise_to_full_allowed);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => {
            let (entry, who) = args[2].split_once('_').unwrap();
            let (count, reps) = if args[3] == "M" { (100, 1000) } else { (100_000, 1) };
            let (ns, allocs, peak, check) = if who == "hand" { on_hand(entry, count, reps) } else { on_pruv(entry, count, reps) };
            println!("{{\"ns\":{ns},\"allocs\":{allocs},\"peak_heap\":{peak},\"check\":{check}}}");
        }
        _ => panic!("usage: cases <file> | perf <entry>_<hand|pruv> <M|L>"),
    }
}
