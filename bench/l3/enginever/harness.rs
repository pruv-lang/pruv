#![allow(dead_code, unused_imports)]
// LMAP-BQ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes,
// hand and Pruv alternating inside every round.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods; every entry takes `&str` / `i64` / `bool` and
// gives `bool` / a String: a std String on rs/rust, a PruvOwned<u8> on rs/llvm, both read as bytes through `By`
// (@BY@ adds the rs/llvm impl).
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

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

trait By { fn by(&self) -> &[u8]; }
impl By for String { fn by(&self) -> &[u8] { self.as_bytes() } }
impl By for str { fn by(&self) -> &[u8] { self.as_bytes() } }
impl By for &str { fn by(&self) -> &[u8] { self.as_bytes() } }
@BY@

fn hex<T: By + ?Sized>(s: &T) -> String {
    let s = s.by();
    if s.is_empty() { return "-".to_string(); }
    s.iter().map(|b| format!("{b:02x}")).collect()
}

// A text as the case writes it: `-` or chunks `<hex>*<count>` joined by `,`, each chunk repeated count times.
fn text_of(t: &str) -> String {
    let mut s = String::new();
    if t == "-" || t == "u" { return s; }
    for chunk in t.split(',') {
        let (h, k) = chunk.split_once('*').unwrap();
        let piece = unhex(h);
        for _ in 0..k.parse::<usize>().unwrap() { s.push_str(&piece); }
    }
    s
}

fn b(x: bool) -> &'static str { if x { "1" } else { "0" } }

// a `has` + text pair: the text when present, `_` when absent and empty, `X<hex>` when absent but a text came back
fn opt<T: By + ?Sized>(has: bool, s: &T) -> String {
    if has { hex(s) } else if s.by().is_empty() { "_".to_string() } else { format!("X{}", hex(s)) }
}

fn flag(t: &str) -> bool { t == "1" }

// One case on one lane: `$m` the module. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        match t[0] {
            "P" => {
                let (h, a) = (flag(t[1]), text_of(t[2]));
                if $m::parse_semver_ok(h, &a) {
                    let pre = if $m::parse_semver_pre_has(h, &a) { hex(&$m::parse_semver_pre(h, &a)) } else { "_".to_string() };
                    format!("S{}|{}|{}|{}", $m::parse_semver_major(h, &a), $m::parse_semver_minor(h, &a), $m::parse_semver_patch(h, &a), pre)
                } else { "N".to_string() }
            }
            "V" => {
                let (ah, a, bh, bb) = (flag(t[1]), text_of(t[2]), flag(t[3]), text_of(t[4]));
                if $m::compare_versions_has(ah, &a, bh, &bb) { $m::compare_versions(ah, &a, bh, &bb).to_string() } else { "N".to_string() }
            }
            "K" => {
                let (s, a) = (flag(t[1]), text_of(t[2]));
                if $m::pick_ok(s, &a) { hex(&$m::pick_text(s, &a)) } else { "N".to_string() }
            }
            "H" => $m::channel_code(flag(t[1]), &text_of(t[2])).to_string(),
            "D" => hex(&$m::claude_config_dir(flag(t[1]), &text_of(t[2]), &text_of(t[3]), t[4].parse().unwrap())),
            "M" => hex(&$m::managed_settings_path(t[1].parse().unwrap())),
            "T" => hex(&$m::title_of(&text_of(t[1]), &text_of(t[2]))),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// versions a host compares: plain, `v`, build tags, prereleases with numeric / text / long dotted ids
const VERSIONS: [&str; 12] = [
    "1.2.3", "v1.2.3", "2.0.0", "1.2.3-rc.1", "1.2.3-rc.2", "1.2.3-rc.10", "0.130.0+build.7", "1.2.3-alpha.beta.12.x-y.0001",
    "1.2.3-alpha.beta.12.x-y.0001.long-dotted-identifier-segment.99.another-long-segment-name.7",
    "1.2.3-alpha.beta.12.x-y.0001.long-dotted-identifier-segment.99.another-long-segment-name.8",
    " 2.1.140 ", "1.2.3-0.20261204.123456789012345",
];
// a Markdown file of about `bytes`: blank and white-space lines, then a long `# ` heading (Hangul, an emoji) and a body
fn markdown(bytes: usize) -> String {
    let mut s = String::with_capacity(bytes + 2048);
    while s.len() + 1600 < bytes { s.push_str("   \t \r\n\n  \r\n"); }
    s.push_str("#   엔진 최신 판 조회와 비교 규칙 정리 ");
    while s.len() + 200 < bytes.max(1400) { s.push_str("판 비교 😀 notes "); }
    s.push_str("\nbody line\n");
    s
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// one perf lane: (name, calls per round, the round)
type Lane = (String, usize, Box<dyn Fn() -> u64>);

macro_rules! lanes {
    ($m:ident, $cell:expr, $tag:literal) => {{
        let cell: &'static str = $cell;
        let f: Vec<&'static str> = cell.split(':').collect();
        let mut v: Vec<Lane> = Vec::new();
        let n: usize = f[1].parse().unwrap();
        match f[0] {
            // compareVersions (both entries: has and value) over n pairs
            "compare" => {
                let ps: &'static Vec<(&'static str, &'static str)> = Box::leak(Box::new((0..n)
                    .map(|k| (VERSIONS[k % 12], VERSIONS[(k * 7 + 3) % 12])).collect()));
                let reps = (200_000 / n).max(1);
                v.push((format!("compare_{}", $tag), reps * n, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps { for (a, bb) in ps.iter() {
                        let (a, bb) = (black_box(*a), black_box(*bb));
                        sum += $m::compare_versions_has(true, a, true, bb) as u64 + ($m::compare_versions(true, a, true, bb) + 1) as u64;
                    } }
                    sum
                })));
            }
            // titleOf on a Markdown file of n bytes
            "title" => {
                let t: &'static String = Box::leak(Box::new(markdown(n)));
                let reps = (8_000_000 / n).max(1);
                v.push((format!("title_{}", $tag), reps, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps { sum += $m::title_of(black_box(t.as_str()), "notes/engine-update.md").by().len() as u64; }
                    sum
                })));
            }
            c => panic!("bad cell {c}"),
        }
        v
    }};
}

// hand and Pruv lanes alternate inside every round (hand, Pruv, hand, Pruv, ...), so drift hits both alike
fn perf(rounds: usize, cell: &str) {
    let cell: &'static str = Box::leak(cell.to_string().into_boxed_str());
    let hands = lanes!(hand, cell, "hand");
    let pruvs = lanes!(sol, cell, "pruv");
    for ((hn, hc, hf), (pn, pc, pf)) in hands.iter().zip(pruvs.iter()) {
        black_box(hf());
        black_box(pf());
        let (mut ht, mut pt) = (Vec::new(), Vec::new());
        let (mut ha, mut pa, mut hs, mut ps) = (0u64, 0u64, 0u64, 0u64);
        for _ in 0..rounds {
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            hs = black_box(hf());
            ht.push(t.elapsed().as_nanos());
            let a1 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            ps = black_box(pf());
            pt.push(t.elapsed().as_nanos());
            ha += a1 - a0;
            pa += ALLOCS.load(Ordering::Relaxed) - a1;
        }
        for (name, calls, times, allocs, sum) in [(hn, hc, ht, ha, hs), (pn, pc, pt, pa, ps)] {
            let m = median(times.clone());
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{},\"check\":{sum},\"times\":{:?}}}",
                m as f64 / *calls as f64, allocs / rounds as u64, times);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
