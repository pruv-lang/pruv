#![allow(dead_code, unused_imports)]
// LMAP-CC harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots; OUTIMPL holds the llvm text impl (the results
// are bool / i64 / String / Option<String> / Vec<String>; a bare `String` result is a PruvOwned<u8> on rs/llvm, read
// through the `Bytes` trait, run.py fills OUTIMPL with that impl). Encodings as
// judge.mjs: a text is the hex of its UTF-8 bytes (`-` empty); the value kind `s` is a string, any other kind is a
// non-string and the port gets (false, "").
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
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn text<T: Bytes>(t: T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &str) -> String {
    if s.is_empty() { return "-".to_string(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
fn list(l: &[String]) -> String { if l.is_empty() { "-".to_string() } else { l.iter().map(|s| hx(s)).collect::<Vec<_>>().join(",") } }
fn opt(o: Option<String>) -> String { match o { Some(s) => format!("S{}", hx(&s)), None => "N".to_string() } }

macro_rules! consts {
    ($m:ident) => {
        format!("{}|{}|{}|{}|{}|{}|{}|{}", list(&$m::conversation_colors()), list(&$m::conversation_legacy_colors()),
                hx(&text($m::default_conversation_color())), $m::conversation_tag_name_max(), $m::conversation_tag_max(),
                list(&$m::conversation_color_styles()), list(&$m::conversation_color_strengths()),
                hx(&text($m::default_conversation_color_strength())))
    };
}

// C | I kind value | N kind value
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => (consts!(hand), consts!(sol)),
        "I" | "N" => {
            let is_string = w[1] == "s";
            let v = if is_string { unhex(w[2]) } else { String::new() };
            if w[0] == "I" {
                ((hand::is_conversation_color(is_string, &v) as u8).to_string(),
                 (sol::is_conversation_color(is_string, &v) as u8).to_string())
            } else {
                (opt(hand::normalize_conversation_color(is_string, &v)), opt(sol::normalize_conversation_color(is_string, &v)))
            }
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// `n` values (is_string, text): presets, legacy names, lower and upper / mixed hex, near misses one byte off
// (`#12345`, `#1234567`, `#12345g`, `Red`, `blue `), and about 1 in 16 non-strings
fn values(n: usize) -> Vec<(bool, String)> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let fixed = ["red", "orange", "amber", "yellow", "lime", "green", "emerald", "teal", "sky", "blue", "indigo", "violet",
                 "purple", "pink", "brown", "gray", "sand", "moss", "slate", "lavender", "rose", "stone", "clay", "olive",
                 "plum", "Red", "blue ", "grey", "", "#12345", "#1234567", "#12345g", "123456", "#ABCDEG", "lavendar"];
    let hexd = b"0123456789abcdefABCDEF";
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        let r = xs(&mut s) % 16;
        if r == 0 {
            v.push((false, String::new()));
        } else if r < 9 {
            v.push((true, fixed[(xs(&mut s) % fixed.len() as u64) as usize].to_string()));
        } else {
            let mut t = String::from("#");
            let upper = r >= 13;
            for _ in 0..6 {
                let k = (xs(&mut s) % if upper { 22 } else { 16 }) as usize;
                t.push(hexd[k] as char);
            }
            v.push((true, t));
        }
    }
    v
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (vs, reps) = if cell == "M" { (values(100), 2000usize) } else { (values(100_000), 2usize) };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("is_hand", Box::new(|| (0..reps).map(|_| {
            black_box(&vs).iter().map(|(b, t)| hand::is_conversation_color(*b, t) as u64).sum::<u64>()
        }).sum())),
        ("is_pruv", Box::new(|| (0..reps).map(|_| {
            black_box(&vs).iter().map(|(b, t)| sol::is_conversation_color(*b, t) as u64).sum::<u64>()
        }).sum())),
        ("norm_hand", Box::new(|| (0..reps).map(|_| {
            black_box(&vs).iter().map(|(b, t)| hand::normalize_conversation_color(*b, t).map_or(0, |s| s.len() as u64 + s.as_bytes()[0] as u64)).sum::<u64>()
        }).sum())),
        ("norm_pruv", Box::new(|| (0..reps).map(|_| {
            black_box(&vs).iter().map(|(b, t)| sol::normalize_conversation_color(*b, t).map_or(0, |s| s.len() as u64 + s.as_bytes()[0] as u64)).sum::<u64>()
        }).sum())),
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
