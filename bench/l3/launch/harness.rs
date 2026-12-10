#![allow(dead_code, unused_imports)]
// LMAP-P harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes in
// alternation; `mem <n> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads the max RSS
// of that process). The compiled Pruv module is @SOL@, the hand Rust @HAND@.
// Words are `x` + hex of their UTF-8 bytes (so the empty word is `x`).
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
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

fn unhex(w: &str) -> String {
    let h = &w[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{b:02x}")); } o }
fn opt(o: Option<String>) -> String { match o { None => "N".into(), Some(v) => format!("S{}", hex(&v)) } }
/// `count:word,word` (each word hex).
fn words(v: &[String]) -> String { format!("{}:{}", v.len(), v.iter().map(|w| hex(w)).collect::<Vec<_>>().join(",")) }
/// The purpose number judge.mjs prints. `Purpose` / `Launch` are separate types in the two modules.
macro_rules! purpose {
    ($m:ident, $p:expr) => {
        match $p { $m::Purpose::Link => 0u64, $m::Purpose::CliStart => 1, $m::Purpose::Quit => 2, $m::Purpose::Backup => 3, $m::Purpose::Normal => 4 }
    };
}
/// `Launch` -> `purpose quit link backup dataArgument explicitRoot`.
macro_rules! row {
    ($m:ident, $l:expr) => {{
        let l = $l;
        format!("{} {} {} {} {} {}", purpose!($m, l.purpose), l.quit as u8, opt(l.link), opt(l.backup), opt(l.data_argument), opt(l.explicit_root))
    }};
}
/// Perf check value of one `Launch`: the purpose number plus the lengths of the present fields.
macro_rules! weigh {
    ($m:ident, $l:expr) => {{
        let l = $l;
        purpose!($m, l.purpose) + [&l.link, &l.backup, &l.data_argument, &l.explicit_root].iter().map(|f| f.as_ref().map_or(0, |s| s.len() as u64)).sum::<u64>()
    }};
}
fn total(v: Vec<String>) -> u64 { v.iter().map(|w| w.len() as u64).sum::<u64>() + v.len() as u64 }

// D argv...        dataDirArgument(argv)
// H flag argv...   hasStandaloneFlag(argv, flag)
// V flag argv...   withoutValueFlag(argv, flag)
// S flag argv...   withoutStandaloneFlag(argv, flag)
// L argv...        classifyLaunch(argv)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let flagged = matches!(w[0], "H" | "V" | "S");
    let flag = if flagged { unhex(w[1]) } else { String::new() };
    let argv: Vec<String> = w[if flagged { 2 } else { 1 }..].iter().map(|x| unhex(x)).collect();
    match w[0] {
        "D" => format!("{}|{}", opt(hand::data_dir_argument(&argv)), opt(sol::data_dir_argument(&argv))),
        "H" => {
            let b = |x: bool| if x { "1" } else { "0" };
            format!("{}|{}", b(hand::has_standalone_flag(&argv, &flag)), b(sol::has_standalone_flag(&argv, &flag)))
        }
        "V" => format!("{}|{}", words(&hand::without_value_flag(&argv, &flag)), words(&sol::without_value_flag(&argv, &flag))),
        "S" => format!("{}|{}", words(&hand::without_standalone_flag(&argv, &flag)), words(&sol::without_standalone_flag(&argv, &flag))),
        "L" => format!("{}|{}", row!(hand, hand::classify_launch(&argv)), row!(sol, sol::classify_launch(&argv))),
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const POOL: [&str; 14] = ["--data-dir", "--data-dir=/tmp/a", "--work-root", "--work-root=/w", "--lair-cli-start", "--lair-quit",
    "--backup-records-to=/b", "--", "--x", "/Users/someone/Lair Data", "C:\\Program Files\\Lair", "lair://open/abc", "", "-v"];

/// n argv lists of 1..=8 words from POOL (no `--lair-link`, so classifyLaunch reads every flag).
fn argvs(n: usize) -> Vec<Vec<String>> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        let k = 1 + (xs(&mut s) % 8) as usize;
        (0..k).map(|_| POOL[(xs(&mut s) % POOL.len() as u64) as usize].to_string()).collect()
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

type Lane<'a> = (&'static str, Box<dyn Fn() -> u64 + 'a>);

// each Pruv lane follows its hand lane
fn lanes<'a>(a: &'a [Vec<String>]) -> Vec<Lane<'a>> {
    let flag = "--lair-cli-start";
    vec![
        ("data_dir_hand", Box::new(move || a.iter().map(|v| hand::data_dir_argument(black_box(v)).map_or(1, |s| s.len() as u64 + 2)).sum())),
        ("data_dir_pruv", Box::new(move || a.iter().map(|v| sol::data_dir_argument(black_box(v)).map_or(1, |s| s.len() as u64 + 2)).sum())),
        ("has_flag_hand", Box::new(move || a.iter().map(|v| hand::has_standalone_flag(black_box(v), flag) as u64).sum())),
        ("has_flag_pruv", Box::new(move || a.iter().map(|v| sol::has_standalone_flag(black_box(v), flag) as u64).sum())),
        ("without_value_hand", Box::new(move || a.iter().map(|v| total(hand::without_value_flag(black_box(v), "--data-dir"))).sum())),
        ("without_value_pruv", Box::new(move || a.iter().map(|v| total(sol::without_value_flag(black_box(v), "--data-dir"))).sum())),
        ("without_standalone_hand", Box::new(move || a.iter().map(|v| total(hand::without_standalone_flag(black_box(v), flag))).sum())),
        ("without_standalone_pruv", Box::new(move || a.iter().map(|v| total(sol::without_standalone_flag(black_box(v), flag))).sum())),
        ("classify_hand", Box::new(move || a.iter().map(|v| weigh!(hand, hand::classify_launch(black_box(v)))).sum())),
        ("classify_pruv", Box::new(move || a.iter().map(|v| weigh!(sol, sol::classify_launch(black_box(v)))).sum())),
    ]
}

fn perf(rounds: usize, n: usize) {
    let a = argvs(n);
    let all = lanes(&a);
    for pair in all.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0u64; 2];
        for j in 0..2 { black_box(pair[j].1()); }
        for r in 0..rounds {
            for k in 0..2 {
                let j = (r + k) % 2;
                let start = Instant::now();
                sums[j] = black_box(pair[j].1());
                times[j].push(start.elapsed().as_nanos());
            }
        }
        for j in 0..2 {
            let m = median(times[j].clone());
            println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{m},\"check\":{}}}", pair[j].0, sums[j]);
        }
    }
}

fn mem(n: usize, lane: &str) {
    let a = argvs(n);
    let all = lanes(&a);
    let run = &all.iter().find(|x| x.0 == lane).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
