#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

#[cfg(lane_llvm)]
use sol::pruv_elements::{Clip, ClipMode};
#[cfg(not(lane_llvm))]
use sol::{Clip, ClipMode};

#[cfg(lane_llvm)]
fn text_of(p: &sol::pruv_owned::PruvText) -> &str { p.as_str() }
#[cfg(not(lane_llvm))]
fn text_of(p: &String) -> &str { p.as_str() }

fn hex(text: &str) -> String {
    use std::fmt::Write as _;
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

fn token_text(word: &str) -> String {
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

// The host's line assembly around the port's parts (join rules of clippedTaskOutput; the notice and omitted texts are stubs).
fn compose(text: &str, notice: bool, collected: bool, c: &Clip) -> String {
    let collection = if notice { "NOTICE" } else { "" };
    let omitted = format!("OMIT({})", c.count);
    match c.mode {
        ClipMode::Whole => text.to_string(),
        ClipMode::Plain => [text, collection].iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join("\n"),
        ClipMode::Collected => {
            let middle = [if c.count > 0 { omitted.as_str() } else { "" }, collection].iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" ");
            [text_of(&c.head), middle.as_str(), text_of(&c.tail)].iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join("\n")
        }
        ClipMode::Over => {
            let _ = collected;
            let middle = [omitted.as_str(), collection].iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" ");
            let mut lines = vec![text_of(&c.head).to_string(), middle];
            if !text_of(&c.tail).is_empty() { lines.push(text_of(&c.tail).to_string()); }
            lines.join("\n")
        }
    }
}

fn run(text: &str, tail: usize, notice: bool, collected: &Option<String>) -> String {
    let c = sol::clip_output(text, tail, notice, collected.is_some(), collected.as_deref().unwrap_or(""));
    compose(text, notice, collected.is_some(), &c)
}

fn case(line: &str) -> String {
    let mut t = line.split_whitespace();
    assert_eq!(t.next(), Some("C"));
    let text = token_text(t.next().unwrap());
    let tail: usize = t.next().unwrap().parse().unwrap();
    let notice = t.next().unwrap() == "1";
    let word = t.next().unwrap();
    let collected = if word == "~" { None } else { Some(token_text(word)) };
    hex(&run(&text, tail, notice, &collected))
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

// The timed run covers the port's call and drops its parts; the host line assembly is outside (it is host work).
fn parts_size(c: &Clip) -> usize { text_of(&c.head).len() + text_of(&c.tail).len() + c.count }

fn smoke(rounds: usize) {
    let mixed: String = (0..20_480).map(|i| if i % 11 == 0 { '😀' } else if i % 7 == 0 { 'é' } else { (b'a' + (i % 26) as u8) as char }).collect();
    let mid: Vec<String> = (0..2000).map(|k| format!("{k}{mixed}")).collect();
    cell("clip_output M", rounds, || {
        let mut sum = 0usize;
        for text in &mid { sum += parts_size(&black_box(sol::clip_output(black_box(text), 1200, false, false, ""))); }
        sum
    });
    let big: String = mixed.repeat(100);
    let large: Vec<String> = (0..20).map(|k| format!("{k}{big}")).collect();
    cell("clip_output L", rounds, || {
        let mut sum = 0usize;
        for text in &large { sum += parts_size(&black_box(sol::clip_output(black_box(text), 1200, true, false, ""))); }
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
