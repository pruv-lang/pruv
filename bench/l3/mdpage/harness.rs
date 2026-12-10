#![allow(dead_code, unused_imports)]
// LMAP-AR / LMAP-XZ harness: `cases <texts> <cases>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <bytes>`
// times both lanes. The compiled Pruv module and the hand Rust are the two `#[path]` mods. One source serves rs/rust and
// rs/llvm: the `String` result (`PruvText` on llvm, K14G2-S1) is read through `as_str()`.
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
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn hx(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

// The caller's next offset: the number in the last line's `offset=N)`, None at the end.
fn next_of(page: &[u8]) -> Option<usize> {
    let s = std::str::from_utf8(page).unwrap();
    let last = s.rsplit('\n').next().unwrap();
    match last.rfind("offset=") {
        Some(k) if last.ends_with(')') => last[k + 7..last.len() - 1].parse().ok(),
        _ => None,
    }
}

macro_rules! lang {
    ($m:ident, $s:expr) => {
        match $s { "0" => $m::Lang::Ko, "1" => $m::Lang::En, "2" => $m::Lang::Ja, _ => $m::Lang::Zh }
    };
}
macro_rules! area {
    ($m:ident, $s:expr) => {
        match $s { "0" => $m::MdArea::Main, "1" => $m::MdArea::Article, "2" => $m::MdArea::Body, _ => $m::MdArea::Whole }
    };
}
fn revision(s: &str) -> Option<u64> { if s == "n" { None } else { Some(s.parse().unwrap()) } }

// One case on one lane.
macro_rules! case {
    ($m:ident, $texts:expr, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        match t[0] {
            "P" => {
                let text = &$texts[t[1].parse::<usize>().unwrap()];
                let p = $m::md_page(text, area!($m, t[2]), t[3] == "1", t[4].parse().unwrap(), t[5].parse().unwrap(),
                    &unhex(t[6]), lang!($m, t[7]));
                hx(p.as_str().as_bytes())
            }
            "C" => {
                let text = &$texts[t[1].parse::<usize>().unwrap()];
                let head = unhex(t[5]);
                let mut pages = Vec::new();
                let mut off = 0usize;
                loop {
                    let p = $m::md_page(text, area!($m, t[2]), t[3] == "1", t[4].parse().unwrap(), off, &head,
                        lang!($m, t[6]));
                    pages.push(hx(p.as_str().as_bytes()));
                    let next = next_of(p.as_str().as_bytes());
                    let Some(next) = next else { break };
                    if pages.len() > 100000 { panic!("chain does not end"); }
                    off = next;
                }
                pages.join(",")
            }
            "F" => $m::md_copy_fits(t[1] == "1", &unhex(t[2]), t[3].parse().unwrap(), t[4] == "1", revision(t[5]),
                &unhex(t[6]), t[7].parse().unwrap(), t[8] == "1", revision(t[9])).to_string(),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// Mixed text of about `size` bytes: ASCII words, Hangul, emoji, line ends every 40..120 bytes.
fn page_text(size: usize) -> String {
    let parts = ["The quick brown fox ", "jumps over ", "한글 본문 줄이 ", "이어집니다. ", "emoji 😀 ", "🎉🚀 ", "é à ü "];
    let mut s = String::new();
    let mut k = 0usize;
    let mut line = 0usize;
    while s.len() < size {
        let p = parts[(k * 7 + k / 3) % parts.len()];
        s.push_str(p);
        line += p.len();
        if line > 40 + (k * 13) % 80 { s.push('\n'); line = 0; }
        k += 1;
    }
    s
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $text:expr, $tag:literal) => {{
        let text: &'static str = $text;
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            // read the whole copy page by page, as the caller does
            (format!("chain_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                let mut off = 0usize;
                loop {
                    let p = $m::md_page(black_box(text), $m::MdArea::Main, false, 2, off, "url: https://example.com/a",
                        $m::Lang::En);
                    sum += p.as_str().len() as u64;
                    let Some(next) = next_of(p.as_str().as_bytes()) else { break };
                    off = next;
                }
                sum
            })),
            // 64 reads at spread offsets (some between surrogate halves)
            (format!("spread_{}", $tag), Box::new(move || {
                let n = text.encode_utf16().count();
                let mut sum = 0u64;
                for k in 0..64 {
                    let off = n * k / 64;
                    sum += $m::md_page(black_box(text), $m::MdArea::Body, true, 0, off, "url: https://example.com/a",
                        $m::Lang::Ko).as_str().len() as u64;
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, size: usize) {
    let text: &'static str = Box::leak(page_text(size).into_boxed_str());
    let mut all = lanes!(hand, text, "hand");
    all.extend(lanes!(sol, text, "pruv"));
    for (name, f) in all.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let live0 = LIVE.load(Ordering::Relaxed);
        PEAK.store(live0, Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let peak = PEAK.load(Ordering::Relaxed) - live0;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{size},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"peak_bytes\":{peak},\"check\":{sum}}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let texts: Vec<String> = std::fs::read_to_string(&args[2]).unwrap().lines().map(unhex).collect();
            let text = std::fs::read_to_string(&args[3]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, texts, line), case!(sol, texts, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <texts> <cases> | perf <rounds> <bytes>"),
    }
}
