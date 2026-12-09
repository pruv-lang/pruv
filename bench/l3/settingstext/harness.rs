#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// hand, rs/rust and rs/llvm share the API: `settings_text1(&str) -> Option<String>`.
fn settings(text: &str) -> Option<String> { sol::settings_text1(text) }
fn settings_len(text: &str) -> usize { sol::settings_text1(text).map_or(0, |t| t.len() + 1) }

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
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

// Wire: `S text`, the body's JSON.stringify text as UTF-8 hex (`-` empty). Answer: hex text, `~` undefined.
fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_string();
    let out = match op.as_str() {
        "S" => { let text = t.text(); settings(&text).map_or("~".to_string(), |k| hex(&k)) }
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

// A settings body like Lair's `settings.changed` payload: `pad` filler members before and after newChatDefault, and
// `accounts` engines of which every `nulls`-th is null (0: none).
fn body(accounts: usize, nulls: usize, pad: usize, salt: usize) -> String {
    let mut out = String::from("{\"theme\":\"dark\",\"fontSize\":14");
    let filler = |out: &mut String, from: usize| {
        let mut i = from;
        let target = out.len() + pad / 2;
        while out.len() < target {
            write!(out, ",\"pane{i}\":{{\"title\":\"caf\u{e9} \\\"q\\\" \u{1f600} {}\",\"open\":true,\"n\":{}}}", i * 31 + salt, i).unwrap();
            i += 1;
        }
    };
    filler(&mut out, 0);
    out.push_str(",\"newChatDefault\":{\"engine\":\"codex\",\"accounts\":{");
    for i in 0..accounts {
        if i > 0 { out.push(','); }
        if nulls > 0 && i % nulls == nulls - 1 { write!(out, "\"engine{i}\":null").unwrap(); }
        else { write!(out, "\"engine{i}\":\"acc_{:08x}\"", i * 2654435761 + salt).unwrap(); }
    }
    out.push_str("},\"model\":\"gpt\",\"effort\":\"high\"}");
    filler(&mut out, 1000);
    out.push('}');
    out
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // settings_text1 S: 1e6 calls over 8 bodies of about 1 KiB, 10 accounts with 2 null.
    let small: Vec<String> = (0..8).map(|s| body(10, 5, 640, s)).collect();
    cell("settings_text1 S", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += black_box(settings_len(black_box(&small[i % 8]))); }
        sum
    });
    // settings_text1 M: 1e5 calls over 8 bodies of about 16 KiB, 50 accounts with every 7th null.
    let mid: Vec<String> = (0..8).map(|s| body(50, 7, 15 * 1024, s)).collect();
    cell("settings_text1 M", rounds, || {
        let mut sum = 0usize;
        for i in 0..100_000usize { sum += black_box(settings_len(black_box(&mid[i % 8]))); }
        sum
    });
    // settings_text1 none_S: 1e6 calls over 8 bodies of about 1 KiB, 10 accounts, none null (undefined early return).
    let none: Vec<String> = (0..8).map(|s| body(10, 0, 640, s)).collect();
    cell("settings_text1 none_S", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += black_box(settings_len(black_box(&none[i % 8]))); }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("sizes") => {
            for (a, n, p) in [(10, 5, 640), (50, 7, 15 * 1024), (10, 0, 640)] {
                let b = body(a, n, p, 0);
                println!("{} {:?}", b.len(), settings(&b).map(|t| t.len()));
            }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | sizes | smoke ROUNDS"),
    }
}
