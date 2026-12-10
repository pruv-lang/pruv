#![allow(dead_code, unused_imports)]
// LMAP-DS / LMAP-ZB harness: `cases <file>` prints `<hand>\t<pruv>` per case line (encodings as judge.mjs);
// `perf <rounds> <cell>` times both lanes (smoke); `mem <cell> <lane>` runs one lane once and prints its allocations
// and peak heap (run.py reads the max RSS of that process). Cells: selection_range on 1,000-byte (M, 10,000 calls) /
// 100,000-byte (L, 1,000 calls) selections of mixed Hangul / ASCII / emoji with a leading LF and trailing LF + U+3000;
// link_kept and web_url on 1,000-byte (M) / 100,000-byte (L) links, 10,000 calls each; page_menu_facts (M only) on a
// 1,000-byte link, the same as the image address, and a 1,000-byte selection, 10,000 calls. The compiled Pruv module and
// hand Rust are the SOL / HAND path slots. The packet encodings live only here.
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

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { if b.is_empty() { "-".to_string() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }
fn text(w: &str) -> String { if w == "-" { String::new() } else { unhex(w) } }
fn tf(v: bool) -> String { (if v { "T" } else { "F" }).to_string() }

// the position of a variant in PREVIEW_PAGE_MENU_ITEMS, and the host slice of a selection span (`N` for none)
macro_rules! rank {
    ($m:ident, $x:expr) => {
        match $x {
            $m::MenuItem::LinkNewTab => 0, $m::MenuItem::LinkCopy => 1, $m::MenuItem::ImageSave => 2,
            $m::MenuItem::ImageCopy => 3, $m::MenuItem::SelectionCopy => 4, $m::MenuItem::SelectionToChat => 5,
            $m::MenuItem::Back => 6, $m::MenuItem::Forward => 7, $m::MenuItem::Reload => 8, $m::MenuItem::Find => 9,
            $m::MenuItem::Inspect => 10,
        }
    };
}
macro_rules! sel {
    ($t:expr, $r:expr) => {
        match $r { None => "N".to_string(), Some(s) => hex($t[s.start as usize..s.end as usize].as_bytes()) }
    };
}

macro_rules! lanes {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        let i = |k: usize| -> i64 { w[k].parse().unwrap() };
        match w[0] {
            "C" => format!("{},{},{}", $m::menu_text_limit(), $m::human_basis_ms(), $m::link_limit()),
            "H" => {
                let basis = if i(1) != 0 { Some($m::Basis { doc: i(2), human_gen: i(3), at: i(4) }) } else { None };
                tf($m::human_basis_valid(basis, i(5), i(6), i(7)))
            }
            "L" => {
                let f = |k: usize| -> f64 { w[k].parse().unwrap() };
                let a = $m::MenuLayout { x: i(1), y: i(2), width: i(3), height: i(4), factor: f(9) };
                let b = $m::MenuLayout { x: i(5), y: i(6), width: i(7), height: i(8), factor: f(10) };
                tf($m::same_layout(&a, &b))
            }
            "W" => tf($m::web_url(&text(w[1]))),
            "K" => tf($m::link_kept(&text(w[1]))),
            "S" => { let t = text(w[1]); sel!(t, $m::selection_range(&t)) }
            "F" => {
                let (link, src, media, sl) = (text(w[1]), text(w[2]), text(w[3]), text(w[4]));
                let f = $m::page_menu_facts(&link, &src, &media, &sl);
                format!("{},{},{},{},{}", tf(f.link), tf(f.link_web), tf(f.image), tf(f.has_image), sel!(sl, f.selection))
            }
            "M" => {
                let (link, src, sl) = (text(w[1]), text(w[2]), text(w[4]));
                let media = if w[3] == "I" { "image" } else { "none" };
                let f = $m::page_menu_facts(&link, &src, media, &sl);
                let state = $m::NavState { can_back: w[5] == "1", can_forward: w[6] == "1", human_download: w[7] == "1" };
                $m::page_menu_items(&f, state).iter().map(|x| rank!($m, x).to_string()).collect::<Vec<_>>().join(",")
            }
            _ => panic!("bad case {}", $line),
        }
    }};
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// a selection of exactly `n` bytes: LF, then words of Hangul / ASCII / emoji with spaces, then LF + U+3000
fn selection(n: usize, seed: u64) -> String {
    let mut s = seed;
    let words = ["선택한", "page", "글을", "menu", "😀", "대화에", "copy", "넣기", "text"];
    let mut t = String::from("\n");
    while t.len() + 4 < n {
        t.push_str(words[(xs(&mut s) % words.len() as u64) as usize]);
        t.push(' ');
    }
    while t.len() + 4 > n { t.pop(); }
    while !t.is_char_boundary(t.len()) { t.pop(); }
    while t.len() + 4 < n { t.push('x'); }
    t.push('\n');
    t.push('\u{3000}');
    t
}

// a link of exactly `n` bytes: `https://example.com/` then path chars with some Hangul (counted as one unit each)
fn link(n: usize, seed: u64) -> String {
    let mut s = seed;
    let parts = ["path/", "q?a=1&", "한글", "%20", "x"];
    let mut t = String::from("HTTPS://example.com/");
    while t.len() < n { t.push_str(parts[(xs(&mut s) % parts.len() as u64) as usize]); }
    while t.len() > n { t.pop(); }
    while t.len() < n { t.push('z'); }
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

type F = Box<dyn Fn() -> u64>;

macro_rules! span_sum {
    ($r:expr) => { match $r { None => 0u64, Some(s) => ((s.start as u64) << 32) + s.end as u64 } };
}
macro_rules! facts_sum {
    ($f:expr) => {{
        let f = $f;
        f.link as u64 + 2 * f.link_web as u64 + 4 * f.image as u64 + 8 * f.has_image as u64 + span_sum!(f.selection)
    }};
}

// hand / pruv pairs, hand first
fn cell_lanes(cell: &str) -> Vec<(&'static str, F)> {
    let (bytes, sel_calls) = if cell == "M" { (1_000usize, 10_000usize) } else { (100_000usize, 1_000usize) };
    let calls = 10_000usize;
    let sels: &'static [String] = Box::leak(vec![selection(bytes, 0x9E3779B97F4A7C15), selection(bytes, 0x2545F4914F6CDD1D)].into_boxed_slice());
    let links: &'static [String] = Box::leak(vec![link(bytes, 0x9E3779B97F4A7C15), link(bytes, 0x2545F4914F6CDD1D)].into_boxed_slice());
    let mut lanes: Vec<(&'static str, F)> = vec![
        ("sel_hand", Box::new(move || (0..sel_calls).map(|r| span_sum!(hand::selection_range(black_box(&sels[r % 2])))).fold(0, u64::wrapping_add))),
        ("sel_pruv", Box::new(move || (0..sel_calls).map(|r| span_sum!(sol::selection_range(black_box(&sels[r % 2])))).fold(0, u64::wrapping_add))),
        ("link_hand", Box::new(move || (0..calls).map(|r| hand::link_kept(black_box(&links[r % 2])) as u64).sum())),
        ("link_pruv", Box::new(move || (0..calls).map(|r| sol::link_kept(black_box(&links[r % 2])) as u64).sum())),
        ("web_hand", Box::new(move || (0..calls).map(|r| hand::web_url(black_box(&links[r % 2])) as u64).sum())),
        ("web_pruv", Box::new(move || (0..calls).map(|r| sol::web_url(black_box(&links[r % 2])) as u64).sum())),
    ];
    if cell == "M" {
        lanes.push(("facts_hand", Box::new(move || (0..calls).map(|r| { let (l, s) = (&links[r % 2], &sels[r % 2]); facts_sum!(hand::page_menu_facts(black_box(l), black_box(l), black_box("image"), black_box(s))) }).fold(0, u64::wrapping_add))));
        lanes.push(("facts_pruv", Box::new(move || (0..calls).map(|r| { let (l, s) = (&links[r % 2], &sels[r % 2]); facts_sum!(sol::page_menu_facts(black_box(l), black_box(l), black_box("image"), black_box(s))) }).fold(0, u64::wrapping_add))));
    }
    lanes
}

fn perf(rounds: usize, cell: &str) {
    let lanes = cell_lanes(cell);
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

fn mem(cell: &str, lane: &str) {
    let lanes = cell_lanes(cell);
    let run = &lanes.iter().find(|x| x.0 == lane).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}\t{}", lanes!(hand, line), lanes!(sol, line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        "mem" => mem(&args[2], &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L> | mem <M|L> <lane>"),
    }
}
