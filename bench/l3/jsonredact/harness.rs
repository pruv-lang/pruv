#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// hand, rs/rust and rs/llvm share the API here: &str and &Vec<String> in (rs/rust takes &Vec, LMAPUW-G1), Option<String> out.
fn redact(text: &str, keys: &Vec<String>, escaped: &Vec<String>, redact_keys: bool) -> Option<String> {
    sol::redact_value(text, keys, escaped, redact_keys)
}
fn mask(text: &str) -> Option<String> { sol::mask_secrets(text) }

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn text(&mut self) -> String { unhex(self.token()) }
    // `-` or `k<hex>` items joined by `,`.
    fn list(&mut self) -> Vec<String> {
        let word = self.token();
        if word == "-" { return Vec::new(); }
        word.split(',').map(|item| unhex(&item[1..])).collect()
    }
}

fn unhex(word: &str) -> String {
    if word == "-" || word.is_empty() { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// Wire: `R redactKeys keys escaped text` redactValue, `M text` maskSecrets; texts are UTF-8 hex (`-` empty), lists as
// Tokens::list. Answers: the hex of the result text, `~` for None.
fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_string();
    let out = match op.as_str() {
        "R" => {
            let redact_keys = t.token() == "1";
            let keys = t.list();
            let escaped = t.list();
            let text = t.text();
            redact(&text, &keys, &escaped, redact_keys).map_or("~".to_string(), |r| hex(&r))
        }
        "M" => { let text = t.text(); mask(&text).map_or("~".to_string(), |r| hex(&r)) }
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

// A record of `n` members (secret-named and plain keys, strings holding registered keys, escapes, multi-byte text,
// arrays, numbers, nulls) with nested records `depth` more levels.
fn record(n: usize, depth: usize, salt: usize) -> String {
    let mut out = String::from("{");
    for i in 0..n {
        if i > 0 { out.push(','); }
        let k = (i * 7919 + salt * 104729) % 1_000_003;
        match i % 10 {
            0 => write!(out, "\"id\":\"item-{k}\"").unwrap(),
            1 => write!(out, "\"count{i}\":{k}").unwrap(),
            2 => write!(out, "\"apiKey{i}\":\"sk-live-{:012}\"", k % 20).unwrap(),
            3 => write!(out, "\"title{i}\":\"caf\u{e9} \\\"quoted\\\" \u{1f600} text {k}\"").unwrap(),
            4 => write!(out, "\"tabKey{i}\":\"{}\"", ["done", "failed", "pending"][i % 3]).unwrap(),
            5 => write!(out, "\"list{i}\":[1,2,{{\"token\":3}},\"x sk-live-{:012} y\"]", (k + 3) % 20).unwrap(),
            6 if depth > 0 => write!(out, "\"child{i}\":{}", record(12, depth - 1, salt + i)).unwrap(),
            6 => write!(out, "\"moved\":true").unwrap(),
            7 => write!(out, "\"note{i}\":\"{}\"", "n".repeat(40 + i % 300)).unwrap(),
            8 => write!(out, "\"auth{i}\":null").unwrap(),
            _ => write!(out, "\"path{i}\":\"/Users/x/Projects/\u{d504}\u{b85c}\u{c81d}\u{d2b8}/{k}\\n\"").unwrap(),
        }
    }
    out.push('}');
    out
}

// 20 registered keys; two hold a quote, so they have escaped forms (as addRedacted makes them).
fn registered() -> (Vec<String>, Vec<String>) {
    let mut keys: Vec<String> = (0..18).map(|i| format!("sk-live-{:012}", i)).collect();
    keys.push("pa\"ss-word-01".to_string());
    keys.push("pa\"ss-word-02".to_string());
    let escaped = keys[18..].iter().map(|k| k.replace('"', "\\\"")).collect();
    (keys, escaped)
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    let (keys, escaped) = registered();
    // redact_value M: 10000 calls over 8 records of 200 members nested 3 deep, 20 registered keys.
    let texts: Vec<String> = (0..8).map(|s| record(200, 3, s)).collect();
    cell("redact_value M", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize {
            sum += black_box(redact(black_box(&texts[i % 8]), &keys, &escaped, true)).map_or(0, |r| r.len());
        }
        sum
    });
    // redact_value L: 1000 calls over 4 texts of 64 KiB.
    let big: Vec<String> = (0..4).map(|s| {
        let mut t = record(2000, 1, s);
        while t.len() < 64 * 1024 { t.insert_str(t.len() - 1, ",\"pad\":\"\u{1f600}\\t\u{e9}\""); }
        t
    }).collect();
    cell("redact_value L", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000usize {
            sum += black_box(redact(black_box(&big[i % 4]), &keys, &escaped, true)).map_or(0, |r| r.len());
        }
        sum
    });
    // mask_secrets M: 100000 calls over 8 records of 200 members nested 4 deep.
    let masks: Vec<String> = (0..8).map(|s| record(200, 4, s)).collect();
    cell("mask_secrets M", rounds, || {
        let mut sum = 0usize;
        for i in 0..100_000usize { sum += black_box(mask(black_box(&masks[i % 8]))).map_or(0, |r| r.len()); }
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
