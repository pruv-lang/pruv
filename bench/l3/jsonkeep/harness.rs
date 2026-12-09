#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// One answer read back from any lane (outside timed runs): None is `undefined`, Some(None) the same value, else text.
pub enum Answer { Absent, Same, Keys(String), Truncated(String) }

// hand and rs/rust share the API (&str in, String / Option<String> / Kept out); rs/llvm returns its owned ABI text and
// its pruv_elements::Kept.
#[cfg(not(lane_llvm))]
mod ty {
    use super::{sol, Answer};
    pub fn clip(text: &str, bytes: usize) -> &str { sol::clip_bytes(text, bytes) }
    pub fn limit(text: &str, bytes: usize, extra: &str) -> String { sol::limited(text, bytes, extra) }
    pub fn limit_len(text: &str, bytes: usize, extra: &str) -> usize { sol::limited(text, bytes, extra).len() }
    pub fn keys(text: &str, bytes: usize) -> Option<String> { sol::key_fields(text, bytes) }
    pub fn keys_len(text: &str, bytes: usize) -> usize { sol::key_fields(text, bytes).map_or(0, |k| k.len()) }
    pub fn keep(text: &str, bytes: i64, key_bytes: usize) -> Answer {
        match sol::keep_result(text, bytes, key_bytes) {
            sol::Kept::Absent => Answer::Absent, sol::Kept::Same => Answer::Same,
            sol::Kept::Keys(k) => Answer::Keys(k), sol::Kept::Truncated(t) => Answer::Truncated(t),
        }
    }
}
#[cfg(lane_llvm)]
mod ty {
    use super::{sol, Answer};
    use sol::pruv_elements::Kept;
    pub fn clip(text: &str, bytes: usize) -> &str { sol::clip_bytes(text, bytes) }
    pub fn limit(text: &str, bytes: usize, extra: &str) -> String { sol::limited(text, bytes, extra).as_str().to_string() }
    pub fn limit_len(text: &str, bytes: usize, extra: &str) -> usize { sol::limited(text, bytes, extra).len() }
    pub fn keys(text: &str, bytes: usize) -> Option<String> { sol::key_fields(text, bytes) }
    pub fn keys_len(text: &str, bytes: usize) -> usize { sol::key_fields(text, bytes).map_or(0, |k| k.len()) }
    pub fn keep(text: &str, bytes: i64, key_bytes: usize) -> Answer {
        match sol::keep_result(text, bytes, key_bytes) {
            Kept::Absent => Answer::Absent, Kept::Same => Answer::Same,
            Kept::Keys(k) => Answer::Keys(k.as_str().to_string()), Kept::Truncated(t) => Answer::Truncated(t.as_str().to_string()),
        }
    }
}
use ty::*;

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn int(&mut self) -> i64 { self.token().parse().unwrap() }
    fn text(&mut self) -> String {
        let word = self.token();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// Wire: `C text bytes` clipBytes, `L text bytes extra` limited, `F text bytes` keyFields, `K text bytes keyBytes`
// keepResult; text fields are UTF-8 hex (`-` empty). Answers: hex text, `~` undefined, `=` the same value,
// `K hex` / `T hex` the keys object / the truncated object.
fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_string();
    let out = match op.as_str() {
        "C" => { let text = t.text(); let bytes = t.number(); hex(clip(&text, bytes)) }
        "L" => { let text = t.text(); let bytes = t.number(); let extra = t.text(); hex(&limit(&text, bytes, &extra)) }
        "F" => { let text = t.text(); let bytes = t.number(); keys(&text, bytes).map_or("~".to_string(), |k| hex(&k)) }
        "K" => {
            let text = t.text();
            let bytes = t.int();
            let key_bytes = t.number();
            match keep(&text, bytes, key_bytes) {
                Answer::Absent => "~".to_string(), Answer::Same => "=".to_string(),
                Answer::Keys(k) => format!("K {}", hex(&k)), Answer::Truncated(v) => format!("T {}", hex(&v)),
            }
        }
        other => panic!("unknown operation {other}"),
    };
    assert!(t.0.next().is_none());
    out
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

// A record of `n` members (key fields, long and escaped strings, arrays, nulls) with nested records `depth` more levels.
fn record(n: usize, depth: usize, salt: usize) -> String {
    let mut out = String::from("{");
    for i in 0..n {
        if i > 0 { out.push(','); }
        let k = (i * 7919 + salt * 104729) % 1_000_003;
        match i % 10 {
            0 => write!(out, "\"id\":\"item-{k}\"").unwrap(),
            1 => write!(out, "\"count{i}\":{k}").unwrap(),
            2 => write!(out, "\"rowCount\":{}", k % 997).unwrap(),
            3 => write!(out, "\"title{i}\":\"caf\u{e9} \\\"quoted\\\" \u{1f600} text {k}\"").unwrap(),
            4 => write!(out, "\"status\":\"{}\"", ["done", "failed", "pending"][i % 3]).unwrap(),
            5 => write!(out, "\"list{i}\":[1,2,{{\"id\":3}},\"x\"]").unwrap(),
            6 if depth > 0 => write!(out, "\"child{i}\":{}", record(12, depth - 1, salt + i)).unwrap(),
            6 => write!(out, "\"moved\":true").unwrap(),
            7 => write!(out, "\"nameId\":\"{}\"", "n".repeat(40 + i % 300)).unwrap(),
            8 => write!(out, "\"note{i}\":null").unwrap(),
            _ => write!(out, "\"workFolder\":\"/Users/x/Projects/\u{d504}\u{b85c}\u{c81d}\u{d2b8}/{k}\\n\"").unwrap(),
        }
    }
    out.push('}');
    out
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // key_fields M: 100000 calls over 8 records of 200 members nested 3 deep, 512-byte budget.
    let texts: Vec<String> = (0..8).map(|s| record(200, 3, s)).collect();
    cell("key_fields M", rounds, || {
        let mut sum = 0usize;
        for i in 0..100_000usize { sum += black_box(keys_len(black_box(&texts[i % 8]), 512)); }
        sum
    });
    // limited L: 10000 calls over 4 texts of 64 KiB (quotes, escapes, multi-byte), 4 KiB bytes, extra members.
    let big: Vec<String> = (0..4).map(|s| {
        let mut t = record(2000, 1, s);
        while t.len() < 64 * 1024 { t.insert_str(t.len() - 1, ",\"pad\":\"\u{1f600}\\t\u{e9}\""); }
        t
    }).collect();
    cell("limited L", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize { sum += black_box(limit_len(black_box(&big[i % 4]), 4096, "\"outcome\":\"done\",\"count\":3")); }
        sum
    });
    // clip_bytes M: 1000000 calls over 16 texts cut inside a multi-byte tail (and before real U+FFFD).
    let clips: Vec<(String, usize)> = (0..16usize).map(|s| {
        let mut t = "\u{c548}\u{b155} text ".repeat(40 + s);
        if s % 4 == 0 { t.push_str("\u{fffd}\u{fffd}"); }
        t.push_str("\u{1f600}\u{1f600}tail");
        let cut = t.len() - 6 - s % 3;
        (t, cut)
    }).collect();
    cell("clip_bytes M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { let (t, b) = &clips[i % 16]; sum += black_box(clip(black_box(t), *b)).len(); }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
