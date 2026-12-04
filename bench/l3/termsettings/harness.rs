#![allow(dead_code, unused_imports)]
// LMAP-CE harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots. Encodings as judge.mjs. A field
// token gives the kind code (u / U -> 0 undefined, s -> 1 string, i -> 2 integer, b -> 3 boolean, o -> 4 other) and the
// value; a field whose kind does not carry that value gets a decoy (shell "x", look "editor", theme "paper", style
// "paper", font 20, composer false) so a reader that skips the kind test shows up. A Pruv `String` result is a std String
// on rs/rust and a PruvOwned<u8> on rs/llvm, read through the `Bytes` trait (run.py fills @OUTIMPL@ with the llvm impl).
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
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn hx<T: Bytes>(s: &T) -> String { let s = s.bytes(); if s.is_empty() { "-".into() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }
fn b(x: bool) -> u8 { x as u8 }

fn kind(t: &str) -> i64 {
    match &t[..1] { "u" | "U" => 0, "s" => 1, "i" => 2, "b" => 3, "o" => 4, _ => panic!("bad token {t}") }
}
fn text(t: &str, decoy: &str) -> String { if t.starts_with('s') { unhex(if t.len() == 1 { "-" } else { &t[1..] }) } else { decoy.into() } }
fn int(t: &str) -> i64 { if t.starts_with('i') { t[1..].parse::<i64>().unwrap() } else { 20 } }
fn boolean(t: &str) -> bool { if t.starts_with('b') { t == "b1" } else { false } }
fn list(t: &str) -> Vec<String> { if t == "-" { vec![] } else { t.split(',').map(|x| unhex(if x.len() == 1 { "-" } else { &x[1..] })).collect() } }

struct Rec { sk: i64, s: String, fk: i64, f: i64, ck: i64, c: bool, lk: i64, l: String, tk: i64, t: String, yk: i64, y: String }

fn rec(w: &[&str]) -> Rec {
    Rec { sk: kind(w[0]), s: text(w[0], "x"), fk: kind(w[1]), f: int(w[1]), ck: kind(w[2]), c: boolean(w[2]),
          lk: kind(w[3]), l: text(w[3], "editor"), tk: kind(w[4]), t: text(w[4], "paper"), yk: kind(w[5]), y: text(w[5], "paper") }
}

macro_rules! call {
    ($m:ident, $f:ident, $r:expr, $looks:expr, $themes:expr) => {
        $m::$f($r.sk, &$r.s, $r.fk, $r.f, $r.ck, $r.c, $r.lk, &$r.l, $r.tk, &$r.t, $r.yk, &$r.y, $looks, $themes)
    };
}
macro_rules! consts {
    ($m:ident) => {
        format!("{}|{}|{}|{}|{}|{}|{}|{}", hx(&$m::terminal_settings_key()), hx(&$m::default_shell_id()), $m::default_font_size(),
                b($m::default_composer()), hx(&$m::default_look()), hx(&$m::default_theme()), $m::terminal_font_size_min(),
                $m::terminal_font_size_max())
    };
}
macro_rules! read {
    ($m:ident, $r:expr, $lo:expr, $th:expr) => {
        format!("{}|{}|{}|{}|{}", hx(&call!($m, read_terminal_shell_id, $r, $lo, $th)), call!($m, read_terminal_font_size, $r, $lo, $th),
                b(call!($m, read_terminal_composer, $r, $lo, $th)), hx(&call!($m, read_terminal_look, $r, $lo, $th)),
                hx(&call!($m, read_terminal_theme, $r, $lo, $th)))
    };
}

// C | F token | R shell font composer look theme style looks themes
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => (consts!(hand), consts!(sol)),
        "F" => {
            let (k, v) = (kind(w[1]), int(w[1]));
            (b(hand::valid_terminal_font_size(k, v)).to_string(), b(sol::valid_terminal_font_size(k, v)).to_string())
        }
        "R" => {
            let r = rec(&w[1..7]);
            let (lo, th) = (list(w[7]), list(w[8]));
            (read!(hand, r, &lo, &th), read!(sol, r, &lo, &th))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const LOOKS: [&str; 8] = ["lair", "editor", "card", "minimal", "wt", "d2coding", "mono", "retro"];
const THEMES: [&str; 8] = ["auto", "paper", "dark", "light", "solarized", "nord", "mono", "contrast"];
const STYLES: [&str; 10] = ["lair", "editor", "card", "minimal", "campbell", "paper", "d2coding", "classic", "toString", "Paper"];
const MISSES: [&str; 6] = ["neon", "Lair", "cards", "", "d2coding2", "paper "];

// saved records: one in 3 has a legacy style only (hits and misses), the rest a look / theme that is listed, a miss,
// or a non-string; shell, font and composer vary too
fn perf_recs(count: usize) -> Vec<Rec> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut v = Vec::with_capacity(count);
    let pick = |r: u64, a: &[&str]| a[(r % a.len() as u64) as usize].to_string();
    for _ in 0..count {
        let r = xs(&mut s);
        let legacy = r % 3 == 0;
        let (lk, l) = if legacy { (0, "editor".to_string()) } else {
            match (r >> 4) % 4 { 0 | 1 => (1, pick(r >> 8, &LOOKS)), 2 => (1, pick(r >> 8, &MISSES)), _ => (4, "editor".to_string()) }
        };
        let (tk, t) = match (r >> 12) % 5 { 0 | 1 => (1, pick(r >> 16, &THEMES)), 2 => (1, pick(r >> 16, &MISSES)), 3 => (0, "paper".to_string()), _ => (4, "paper".to_string()) };
        let (yk, y) = if legacy || (r >> 20) % 4 == 0 { (1, pick(r >> 24, &STYLES)) } else { (0, "paper".to_string()) };
        v.push(Rec { sk: 1, s: "zsh".into(), fk: 2, f: 8 + ((r >> 28) % 20) as i64, ck: 3, c: (r >> 32) % 2 == 0, lk, l, tk, t, yk, y });
    }
    v
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (count, reps) = if cell == "M" { (100usize, 1000usize) } else { (100_000usize, 1usize) };
    let recs = perf_recs(count);
    let looks: Vec<String> = LOOKS.iter().map(|s| s.to_string()).collect();
    let themes: Vec<String> = THEMES.iter().map(|s| s.to_string()).collect();
    let (lo, th) = (&looks, &themes);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("look_hand", Box::new(|| (0..reps).map(|_| recs.iter().map(|r| call!(hand, read_terminal_look, black_box(r), lo, th).bytes().len() as u64).sum::<u64>()).sum())),
        ("look_pruv", Box::new(|| (0..reps).map(|_| recs.iter().map(|r| call!(sol, read_terminal_look, black_box(r), lo, th).bytes().len() as u64).sum::<u64>()).sum())),
        ("theme_hand", Box::new(|| (0..reps).map(|_| recs.iter().map(|r| call!(hand, read_terminal_theme, black_box(r), lo, th).bytes().len() as u64).sum::<u64>()).sum())),
        ("theme_pruv", Box::new(|| (0..reps).map(|_| recs.iter().map(|r| call!(sol, read_terminal_theme, black_box(r), lo, th).bytes().len() as u64).sum::<u64>()).sum())),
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
