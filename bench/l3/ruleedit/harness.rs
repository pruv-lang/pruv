#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-BG harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <bytes>` times both lanes;
// `mem <bytes> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads the max RSS).
// Compiled Pruv module: @SOL@ (root.pruv, or a stub when the back end cannot build it: HAVE = false and every line
// prints `wait`). Hand Rust: @HAND@. A `String` result is `String` on rs/rust and `PruvText` on rs/llvm (run.py
// fills @LLVM_OUT@); `Option<String>` and `Vec<String>` results are std types on both back ends.
// Case line: `<op> <hex a> <hex b> <hex d> <flag>` (`~` = empty). Canonical lines as judge.mjs prints them.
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
fn grow(n: usize) { let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64; PEAK.fetch_max(now, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); grow(n); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

const HAVE: bool = @HAVE@;

trait Out { fn b(&self) -> &[u8]; }
impl Out for String { fn b(&self) -> &[u8] { self.as_bytes() } }
@LLVM_OUT@

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> String {
    if s == "~" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

macro_rules! case {
    ($m:ident, $op:expr, $a:expr, $b:expr, $d:expr, $f:expr) => {{
        let (a, b, d): (&str, &str, &str) = ($a, $b, $d);
        match $op {
            "N" => (if $m::newline_crlf(a) { "C" } else { "L" }).to_string(),
            "C" => $m::line_count(a).to_string(),
            "T" => hex($m::flat(a).b()),
            "K" => ($m::contains(a, b) as u8).to_string(),
            "M" => match $m::comment_of(a) { None => "N".to_string(), Some(s) => format!("S{}", hex(s.as_bytes())) },
            "B" => hex($m::body_of(a).b()),
            "P" => hex($m::append_piece(a, &(if $f { Some(b.to_string()) } else { None }), d).b()),
            "L" => format!("V{}", $m::block_lines_of(a).iter().map(|s| hex(s.as_bytes())).collect::<Vec<_>>().join(",")),
            "W" => hex($m::replace_with_link(a, b).b()),
            "O" => hex($m::keep_block_only(a).b()),
            "H" => ($m::has_marker(a) as u8).to_string(),
            "X" => hex($m::excerpt_of(a).b()),
            "Z" => $m::hidden_count(a).to_string(),
            _ => panic!("bad op"),
        }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (a, b, d, f) = (unhex(w[1]), unhex(w[2]), unhex(w[3]), w[4] == "1");
    let h = case!(hand, w[0], &a, &b, &d, f);
    let s = if HAVE { case!(sol, w[0], &a, &b, &d, f) } else { "wait".to_string() };
    format!("{h}|{s}")
}

// Deterministic perf input: a rules file of about `bytes` bytes (CRLF), prose, a managed block of a quarter of the
// lines in the middle, a few hidden chars; the piece is a 1/16 slice of prose taken from the file's tail (so contains
// scans most of the file before it matches).
fn perf_text(bytes: usize) -> (String, String) {
    let nl = "\r\n";
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut word = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    let mut lines: Vec<String> = Vec::new();
    let mut total = 0;
    let mut i = 0;
    while total < bytes {
        let x = word();
        let l = if x % 61 == 0 { format!("- rule {i}: keep \u{200b}{} short ({:x})", x % 97, x >> 40) }
                else { format!("- rule {i}: keep {} lines short ({:x}) <tag>", x % 97, x >> 40) };
        total += l.len() + 2;
        lines.push(l);
        i += 1;
    }
    let n = lines.len();
    let body: Vec<String> = lines[n * 3 / 8..n * 5 / 8].to_vec();
    let mut t = String::from("---\r\ntitle: rules\r\n---\r\n");
    for l in &lines[..n * 3 / 8] { t.push_str(l); t.push_str(nl); }
    t.push_str("<!-- lair:rules:start v1 hash=0123456789ab — managed -->"); t.push_str(nl);
    for l in &body { t.push_str(l); t.push_str(nl); }
    t.push_str(hand::RULES_END); t.push_str(nl);
    for l in &lines[n * 5 / 8..] { t.push_str(l); t.push_str(nl); }
    let piece = lines[n - n / 16 - 1..n - 1].join("\n");
    (t, piece)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

/// `rounds` = None: run `only` once and print its memory instead of timing every lane.
fn perf(rounds: usize, bytes: usize, only: Option<&str>) {
    let (t, piece) = perf_text(bytes);
    let from = Some(String::from("docs/rules/CLAUDE.md"));
    let link = "See @AGENTS.md";
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = Vec::new();
    lanes.push(("append_hand", Box::new(|| hand::append_piece(black_box(&t), black_box(&from), black_box(&piece)).len() as u64)));
    lanes.push(("link_hand", Box::new(|| hand::replace_with_link(black_box(&t), black_box(link)).len() as u64)));
    lanes.push(("keep_hand", Box::new(|| hand::keep_block_only(black_box(&t)).len() as u64)));
    lanes.push(("contains_hand", Box::new(|| hand::contains(black_box(&t), black_box(&piece)) as u64)));
    lanes.push(("hidden_hand", Box::new(|| hand::hidden_count(black_box(&t)) as u64)));
    if HAVE {
        lanes.push(("append_pruv", Box::new(|| sol::append_piece(black_box(&t), black_box(&from), black_box(&piece)).b().len() as u64)));
        lanes.push(("link_pruv", Box::new(|| sol::replace_with_link(black_box(&t), black_box(link)).b().len() as u64)));
        lanes.push(("keep_pruv", Box::new(|| sol::keep_block_only(black_box(&t)).b().len() as u64)));
        lanes.push(("contains_pruv", Box::new(|| sol::contains(black_box(&t), black_box(&piece)) as u64)));
        lanes.push(("hidden_pruv", Box::new(|| sol::hidden_count(black_box(&t)) as u64)));
    }
    if let Some(lane) = only {
        let run = &lanes.iter().find(|l| l.0 == lane).expect("lane").1;
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let a0 = ALLOCS.load(Ordering::Relaxed);
        black_box(run());
        println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
        return;
    }
    for (name, f) in lanes.iter() {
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
        println!("{{\"lane\":\"{name}\",\"n\":{bytes},\"bytes\":{},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}", t.len());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), None),
        "mem" => perf(1, args[2].parse().unwrap(), Some(&args[3])),
        _ => panic!("usage: cases <file> | perf <rounds> <bytes> | mem <bytes> <lane>"),
    }
}
