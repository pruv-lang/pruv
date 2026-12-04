#![allow(dead_code, unused_imports)]
// LMAP-BN harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm
// result type (`PruvOwned<u8>`). `Vec<String>` params and results are std Vec on both back ends. Encodings as
// judge.mjs: text hex (`-` empty), bool 0 / 1, a name list as hex texts joined by `,` (`-` empty).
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

trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
impl Text for &str { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".into() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }
fn list(v: &[String]) -> String { if v.is_empty() { "-".into() } else { v.iter().map(|s| hx(s.as_bytes())).collect::<Vec<_>>().join(",") } }
fn unlist(h: &str) -> Vec<String> { if h == "-" { Vec::new() } else { h.split(',').map(unhex).collect() } }

macro_rules! reasons {
    ($m:ident) => {{
        assert!($m::reason_code_unknown() == 1 && $m::reason_code_outside() == 2 && $m::reason_code_link() == 3 && $m::reason_code_git() == 4);
        assert!($m::write_check_ok(0) && !$m::write_check_ok($m::reason_code_git()));
        format!("{}|{}|{}|{}", hx($m::reason_text_unknown().text()), hx($m::reason_text_outside().text()),
                hx($m::reason_text_link().text()), hx($m::reason_text_git().text()))
    }};
}
// the host's l50..l57 around the pure steps: head = norm(given), full = fold(target); on a match the tail is the target
// after the head's bytes (the fold keeps every byte length), else the whole target
macro_rules! head_names {
    ($m:ident, $p:expr, $given:expr, $target:expr) => {{
        let head = $m::norm($given, $p);
        let full = $m::fold($target, $p);
        let (h, f) = (std::str::from_utf8(head.text()).unwrap(), std::str::from_utf8(full.text()).unwrap());
        let matched = $m::head_match_matched(h, f, $p);
        let off = $m::head_match_tail(h, f, $p);
        let tail: &str = if matched { &$target[head.text().len()..] } else { $target };
        let names: Vec<String> = $m::names_of(tail, $p);
        let git = $m::has_git_part(&names);
        format!("{}|{}|{}|{}|{}|{}", hx(head.text()), hx(full.text()), matched as u8, off, list(&names), git as u8)
    }};
}

// C | D part | G part | W raw | T target | H platform given target | L names
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => (reasons!(hand), reasons!(sol)),
        "D" => { let t = unhex(w[1]); ((hand::device_name(&t) as u8).to_string(), (sol::device_name(&t) as u8).to_string()) }
        "G" => { let t = unhex(w[1]); ((hand::is_git_part(&t) as u8).to_string(), (sol::is_git_part(&t) as u8).to_string()) }
        "W" => { let t = unhex(w[1]); ((hand::windows_unknown(&t) as u8).to_string(), (sol::windows_unknown(&t) as u8).to_string()) }
        "T" => { let t = unhex(w[1]); ((hand::target_precheck(&t) as u8).to_string(), (sol::target_precheck(&t) as u8).to_string()) }
        "H" => {
            let (pl, g, t) = (w[1].parse::<i64>().unwrap(), unhex(w[2]), unhex(w[3]));
            (head_names!(hand, pl, &g, &t), head_names!(sol, pl, &g, &t))
        }
        "L" => { let v = unlist(w[1]); ((hand::has_git_part(&v) as u8).to_string(), (sol::has_git_part(&v) as u8).to_string()) }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// a win32 path of `parts` names after `C:\`, about `bytes` long: no `:` after the drive and no device name, so
// windowsUnknown and the precheck read every byte
fn perf_path(parts: usize, bytes: usize) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let words = ["src", "backend", "Users", "dev", "project", "node_modules", "lair", "work", "notes.md", "a.b.c",
                 "결과", "comx", "con1", "lpt", "auxx"];
    let mut t = String::from("C:\\");
    for i in 0..parts {
        if i > 0 { t.push(if i % 3 == 0 { '/' } else { '\\' }); }
        let w = words[(xs(&mut s) % words.len() as u64) as usize];
        t.push_str(w);
        let want = bytes * (i + 1) / parts;
        while t.len() < want.saturating_sub(1) { t.push('x'); }
    }
    t
}

// a tail of `parts` names joined by `/` and `\` (win32) with no `.git` name, so has_git_part reads every name
fn perf_tail(parts: usize) -> String {
    let mut s: u64 = 0xD1B54A32D192ED03;
    let words = ["src", "backend", ".github", ".gitx", "write-guard.ts", "결과", "a", ".git.x", "node_modules"];
    let mut t = String::new();
    for i in 0..parts {
        if i > 0 { t.push(if i % 2 == 0 { '/' } else { '\\' }); }
        t.push_str(words[(xs(&mut s) % words.len() as u64) as usize]);
    }
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (path, reps_path) = if cell == "M" { (perf_path(6, 80), 4096usize) } else { (perf_path(4000, 65536), 16usize) };
    let (tail, reps_names) = if cell == "M" { (perf_tail(8), 4096usize) } else { (perf_tail(10000), 4usize) };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("winunk_hand", Box::new(|| (0..reps_path).map(|_| {
            let t = black_box(path.as_str());
            hand::windows_unknown(t) as u64 + hand::target_precheck(t) as u64 + 1
        }).sum())),
        ("winunk_pruv", Box::new(|| (0..reps_path).map(|_| {
            let t = black_box(path.as_str());
            sol::windows_unknown(t) as u64 + sol::target_precheck(t) as u64 + 1
        }).sum())),
        ("names_hand", Box::new(|| (0..reps_names).map(|_| {
            let names = hand::names_of(black_box(tail.as_str()), 1);
            names.len() as u64 + hand::has_git_part(&names) as u64
        }).sum())),
        ("names_pruv", Box::new(|| (0..reps_names).map(|_| {
            let names = sol::names_of(black_box(tail.as_str()), 1);
            names.len() as u64 + sol::has_git_part(&names) as u64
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
