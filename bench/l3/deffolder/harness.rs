#![allow(dead_code)]
// LMAP-ACJ harness: `cases` reads one case per line and prints `<hand>|<pruv>`; `perf <rounds>` times both lanes,
// alternating; `rss <cell> <lane> <rounds>` runs one lane alone for max RSS. The compiled Pruv module is @SOL@, the
// hand Rust @HAND@. Texts are hex UTF-8 (`-` is the empty name). One harness serves both back ends: a String result is
// read through `.as_str()` (String on rs/rust, PruvText on rs/llvm).
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn hexed(text: &str) -> String { text.bytes().map(|b| format!("{b:02x}")).collect() }

// default id: `-` none, else `k<hex>`; folders: `-` none, else `<id hex>:<createdAt hex>:<has_path exact real bits>`
// joined by `,`; taken ids: `-` none, else `k<hex>` joined by `,`.
fn default_id(value: &str) -> Option<String> {
    value.strip_prefix('k').map(string)
}
fn items(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').filter(move |_| value != "-")
}
fn candidate(item: &str) -> (String, String, bool, bool, bool) {
    let w: Vec<&str> = item.split(':').collect();
    let bit = |k: usize| w[2].as_bytes()[k] == b'1';
    (string(w[0]), string(w[1]), bit(0), bit(1), bit(2))
}
fn hand_folders(rows: &[(String, String, bool, bool, bool)]) -> Vec<hand::Candidate> {
    rows.iter().cloned().map(|(id, created_at, has_path, exact, real)| hand::Candidate { id, created_at, has_path, exact, real }).collect()
}
fn sol_folders(rows: &[(String, String, bool, bool, bool)]) -> Vec<sol::Candidate> {
    rows.iter().cloned().map(|(id, created_at, has_path, exact, real)| sol::Candidate { id, created_at, has_path, exact, real }).collect()
}
fn hand_pick(p: hand::Pick) -> String {
    match p {
        hand::Pick::Existing(at) => format!("E{at}"),
        hand::Pick::Exact(at) => format!("X{at}"),
        hand::Pick::Real(at) => format!("R{at}"),
        hand::Pick::Create => "C".to_string(),
    }
}
fn sol_pick(p: sol::Pick) -> String {
    match p {
        sol::Pick::Existing(at) => format!("E{at}"),
        sol::Pick::Exact(at) => format!("X{at}"),
        sol::Pick::Real(at) => format!("R{at}"),
        sol::Pick::Create => "C".to_string(),
    }
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    match w[0] {
        "N" => {
            let name = string(w[1]);
            format!("{}|{}", hexed(hand::default_name(&name).as_str()), hexed(sol::default_name(&name).as_str()))
        }
        "P" => {
            let id = default_id(w[1]);
            let rows: Vec<_> = items(w[2]).map(candidate).collect();
            let taken: Vec<String> = items(w[3]).map(|k| string(&k[1..])).collect();
            format!("{}|{}",
                hand_pick(hand::pick_folder(&id, &hand_folders(&rows), &taken)),
                sol_pick(sol::pick_folder(&id, &sol_folders(&rows), &taken)))
        }
        _ => panic!("unknown case {}", w[0]),
    }
}

// ---------------------------------------------------------------- perf
// Every folder matches the owner path and has an earlier createdAt than the one before it; every other folder from the
// end is taken until `taken` ids are used.
fn input(n: usize, taken: usize) -> (Vec<(String, String, bool, bool, bool)>, Vec<String>) {
    let rows: Vec<_> = (0..n).map(|k| (format!("folder-{k:06}"),
        format!("2026-01-01T00:{:02}:{:02}.000Z", (n - k) / 60 % 60, (n - k) % 60), true, true, false)).collect();
    let ids = (0..taken).map(|k| format!("folder-{:06}", n - 1 - 2 * k)).collect();
    (rows, ids)
}

fn code_hand(p: hand::Pick) -> u64 {
    match p { hand::Pick::Existing(at) | hand::Pick::Exact(at) | hand::Pick::Real(at) => at as u64 + 1, hand::Pick::Create => 0 }
}
fn code_sol(p: sol::Pick) -> u64 {
    match p { sol::Pick::Existing(at) | sol::Pick::Exact(at) | sol::Pick::Real(at) => at as u64 + 1, sol::Pick::Create => 0 }
}

// hand and Pruv alternate round by round (round 0 is warm-up); allocations and peak heap are of one call.
fn run_cell(cell: &str, rounds: usize, calls: usize, only: Option<&str>, hand: &dyn Fn() -> u64, pruv: &dyn Fn() -> u64) {
    let lanes: [(&str, &dyn Fn() -> u64); 2] = [("hand", hand), ("pruv", pruv)];
    let mut times = [Vec::new(), Vec::new()];
    let mut sums = [0u64; 2];
    for r in 0..rounds + 1 {
        for i in 0..2 {
            let i = (i + r) % 2;
            if only.map_or(false, |o| o != lanes[i].0) { continue; }
            let start = Instant::now();
            let mut sum = 0u64;
            for _ in 0..calls { sum += black_box((lanes[i].1)()); }
            if r > 0 { times[i].push(start.elapsed().as_nanos()); }
            sums[i] = sum;
        }
    }
    for i in 0..2 {
        if only.map_or(false, |o| o != lanes[i].0) { continue; }
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let a0 = ALLOCS.load(Ordering::Relaxed);
        black_box((lanes[i].1)());
        let (allocs, peak) = (ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
        times[i].sort_unstable();
        let ns = times[i][times[i].len() / 2] as f64 / calls as f64;
        println!("{{\"cell\":\"{cell}\",\"lane\":\"{}\",\"ns\":{ns:.2},\"allocs\":{allocs},\"peak\":{peak},\"check\":{}}}", lanes[i].0, sums[i]);
    }
}

fn perf(rounds: usize, cell_only: Option<&str>, lane_only: Option<&str>) {
    for (cell, n, taken, calls) in [("tiny", 8usize, 0usize, 1_000_000usize), ("M", 1000, 500, 2_000)] {
        if cell_only.map_or(false, |c| c != cell) { continue; }
        let (rows, ids) = input(n, taken);
        let (h, s) = (hand_folders(&rows), sol_folders(&rows));
        let none: Option<String> = None;
        run_cell(cell, rounds, calls, lane_only,
            &|| code_hand(hand::pick_folder(black_box(&none), black_box(&h), &ids)),
            &|| code_sol(sol::pick_folder(black_box(&none), black_box(&s), &ids)));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                println!("{}", case(&line.unwrap()));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), None, None),
        "rss" => perf(args[4].parse().unwrap(), Some(&args[2]), Some(&args[3])),
        _ => panic!("usage: cases | perf <rounds> | rss <cell> <lane> <rounds>"),
    }
}
