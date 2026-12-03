#![allow(dead_code, unused_imports)]
// LMAP-P harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust @HAND@. Only rs/rust builds it: on rs/llvm every entry takes a
// `Vec<String>` (no C ABI, L-LG11 / L-LG13), so run.py checks the exact error and prints `wait` for the cells. Words are `x` + hex of their UTF-8 bytes (so the empty word is `x`).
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
    let h = &w[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{b:02x}")); } o }
fn opt(o: Option<String>) -> String { match o { None => "N".into(), Some(v) => format!("S{}", hex(&v)) } }
/// joined text + ends -> `count:word,word` (each word hex).
fn words(s: &str, ends: &[i64]) -> String {
    let n = ends[0] as usize;
    let mut out = Vec::new();
    let mut at = 0usize;
    for k in 0..n {
        let e = ends[k + 1] as usize;
        out.push(hex(&s[at..e]));
        at = e;
    }
    format!("{n}:{}", out.join(","))
}
fn launch(s: &str, o: &[i64]) -> String {
    let mut parts = vec![o[0].to_string(), o[1].to_string()];
    let mut at = 0usize;
    for f in 0..4 {
        let (present, end) = (o[2 + 2 * f], o[3 + 2 * f] as usize);
        parts.push(if present == 1 { format!("S{}", hex(&s[at..end])) } else { "N".into() });
        at = end;
    }
    parts.join(" ")
}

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
        "V" | "S" => {
            let (mut eh, mut ep) = (vec![0i64; argv.len() + 1], vec![0i64; argv.len() + 1]);
            let (th, tp) = if w[0] == "V" {
                (hand::without_value_flag_test(&argv, &flag, &mut eh), sol::without_value_flag_test(&argv, &flag, &mut ep))
            } else {
                (hand::without_standalone_flag_test(&argv, &flag, &mut eh), sol::without_standalone_flag_test(&argv, &flag, &mut ep))
            };
            format!("{}|{}", words(&th, &eh), words(&tp, &ep))
        }
        "L" => {
            let (mut oh, mut op) = ([0i64; 10], [0i64; 10]);
            let th = hand::classify_launch_test(&argv, &mut oh);
            let tp = sol::classify_launch_test(&argv, &mut op);
            format!("{}|{}", launch(&th, &oh), launch(&tp, &op))
        }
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

fn perf(rounds: usize, n: usize) {
    let a = argvs(n);
    let flag = "--lair-cli-start";
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("data_dir_hand", Box::new(|| a.iter().map(|v| hand::data_dir_argument(black_box(v)).map_or(1, |s| s.len() as u64 + 2)).sum())),
        ("data_dir_pruv", Box::new(|| a.iter().map(|v| sol::data_dir_argument(black_box(v)).map_or(1, |s| s.len() as u64 + 2)).sum())),
        ("has_flag_hand", Box::new(|| a.iter().map(|v| hand::has_standalone_flag(black_box(v), flag) as u64).sum())),
        ("has_flag_pruv", Box::new(|| a.iter().map(|v| sol::has_standalone_flag(black_box(v), flag) as u64).sum())),
        ("without_value_hand", Box::new(|| { let mut e = [0i64; 9]; a.iter().map(|v| hand::without_value_flag_test(black_box(v), "--data-dir", &mut e[..v.len() + 1]).len() as u64 + e[0] as u64).sum() })),
        ("without_value_pruv", Box::new(|| { let mut e = [0i64; 9]; a.iter().map(|v| sol::without_value_flag_test(black_box(v), "--data-dir", &mut e[..v.len() + 1]).len() as u64 + e[0] as u64).sum() })),
        ("without_standalone_hand", Box::new(|| { let mut e = [0i64; 9]; a.iter().map(|v| hand::without_standalone_flag_test(black_box(v), flag, &mut e[..v.len() + 1]).len() as u64 + e[0] as u64).sum() })),
        ("without_standalone_pruv", Box::new(|| { let mut e = [0i64; 9]; a.iter().map(|v| sol::without_standalone_flag_test(black_box(v), flag, &mut e[..v.len() + 1]).len() as u64 + e[0] as u64).sum() })),
        ("classify_hand", Box::new(|| { let mut o = [0i64; 10]; a.iter().map(|v| hand::classify_launch_test(black_box(v), &mut o).len() as u64 + o[0] as u64).sum() })),
        ("classify_pruv", Box::new(|| { let mut o = [0i64; 10]; a.iter().map(|v| sol::classify_launch_test(black_box(v), &mut o).len() as u64 + o[0] as u64).sum() })),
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
