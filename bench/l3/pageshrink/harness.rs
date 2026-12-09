#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// hand, rs/rust and rs/llvm share the API here: &str, bool, Option<i64> and &Vec<String> in (rs/rust takes &Vec,
// LMAPUW-G1), Option<String> out.
fn shrink(reply: &str, screen: bool, offset: Option<i64>, outcome: &str, keys: &Vec<String>, escaped: &Vec<String>) -> Option<String> {
    sol::shrink_page(reply, screen, offset, outcome, keys, escaped)
}
fn long(shown: &str, offset: Option<i64>, key: &str) -> Option<String> { sol::long_value_text(shown, offset, key) }

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn text(&mut self) -> String { unhex(self.token()) }
    // `n` (none) or a decimal integer.
    fn offset(&mut self) -> Option<i64> {
        let word = self.token();
        if word == "n" { None } else { Some(word.parse().unwrap()) }
    }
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

// Wire: `S screen offset keys escaped outcome reply` shrinkPage, `L offset key shown` longValueText; texts are UTF-8
// hex (`-` empty), lists as Tokens::list, offsets as Tokens::offset. Answers: the hex of the result text, `~` for None.
fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_string();
    let out = match op.as_str() {
        "S" => {
            let screen = t.token() == "1";
            let offset = t.offset();
            let keys = t.list();
            let escaped = t.list();
            let outcome = t.text();
            let reply = t.text();
            shrink(&reply, screen, offset, &outcome, &keys, &escaped).map_or("~".to_string(), |r| hex(&r))
        }
        "L" => {
            let offset = t.offset();
            let key = t.text();
            let shown = t.text();
            long(&shown, offset, &key).map_or("~".to_string(), |r| hex(&r))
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

// A page holder of `n` items of about `item` bytes each (ids, numbers, flags, multi-byte text, escapes and, in every
// seventh item, a registered key) with `offset` / `nextOffset` / `more`.
fn page(n: usize, item: usize, salt: usize) -> String {
    let mut out = String::from("{\"items\":[");
    for i in 0..n {
        if i > 0 { out.push(','); }
        let k = (i * 7919 + salt * 104729) % 1_000_003;
        let mut note = match i % 7 {
            0 => format!("x sk-live-{:012} y", k % 20),
            1 => "caf\u{e9} \\\"q\\\" \u{1f600}".to_string(),
            2 => "/Users/x/\u{d504}\u{b85c}\\n".to_string(),
            _ => format!("note {k}"),
        };
        while note.len() + 30 < item { note.push('n'); }
        write!(out, "{{\"id\":{k},\"ok\":{},\"note\":\"{note}\"}}", i % 3 == 0).unwrap();
    }
    write!(out, "],\"total\":{},\"offset\":0,\"nextOffset\":{n},\"more\":false}}", n * 3).unwrap();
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
    // shrink_page M: 10000 calls over 8 pages of 200 items, 6 KiB.
    // Odd calls take the screen channel shape (`{"data": page, ..}`).
    let pages: Vec<String> = (0..8).map(|s| page(200, 30, s)).collect();
    let screens: Vec<String> = pages.iter().map(|p| format!("{{\"ok\":true,\"data\":{p},\"undo\":\"u-1\"}}")).collect();
    cell("shrink_page M", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize {
            let screen = i % 2 == 1;
            let text = if screen { &screens[i % 8] } else { &pages[i % 8] };
            sum += black_box(shrink(black_box(text), screen, None, "\"partial\"", &keys, &escaped)).map_or(0, |r| r.len());
        }
        sum
    });
    // shrink_page L: 1000 calls over 4 pages of 2000 items, 64 KiB.
    let big: Vec<String> = (0..4).map(|s| page(2000, 32, s)).collect();
    cell("shrink_page L", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000usize {
            sum += black_box(shrink(black_box(&big[i % 4]), false, Some(0), "", &keys, &escaped)).map_or(0, |r| r.len());
        }
        sum
    });
    // long_value_text L: 10000 calls over 4 shown texts whose longValue string is 64 KiB, at moving offsets.
    let shown: Vec<String> = (0..4).map(|s| {
        let mut value = String::new();
        let mut i = 0;
        while value.len() < 64 * 1024 {
            match (i + s) % 5 {
                0 => value.push_str("plain ascii line\\n"),
                1 => value.push_str("caf\u{e9} \u{d504}\u{b85c}\u{c81d}\u{d2b8} "),
                2 => value.push_str("\u{1f600}\u{1f680} "),
                3 => value.push_str("\\\"quoted\\\" \\t tab "),
                _ => value.push_str("more text 0123456789 "),
            }
            i += 1;
        }
        format!("{{\"ok\":true,\"result\":{{\"title\":\"t{s}\",\"longValue\":\"{value}\",\"more\":1}}}}")
    }).collect();
    cell("long_value_text L", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize {
            let offset = Some(((i * 7919) % 60_000) as i64);
            sum += black_box(long(black_box(&shown[i % 4]), offset, "longValue")).map_or(0, |r| r.len());
        }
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
