#![allow(dead_code, unused_imports)]
// LMAP-DS harness: `cases <file>` prints `<hand>\t<pruv>` per case line (encodings as judge.mjs); `perf <rounds>
// <cell>` times both lanes (smoke): selection_range on 1,000-byte (M, 10,000 calls) / 100,000-byte (L, 1,000 calls)
// selections of mixed Hangul / ASCII / emoji with a leading LF and trailing LF + U+3000; link_kept and web_url on
// 1,000-byte (M) / 100,000-byte (L) links, 10,000 calls each. The compiled Pruv module and hand Rust are the SOL / HAND
// path slots; OUTIMPL adds the rs/llvm `Vec<i64>` result type (`PruvOwned<i64>`). The host part is here: it composes
// `pageMenuFacts` from the entries (has_image = media 'image', has_image_url = has_image && web_url(src)) and slices
// the selection range once.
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
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

/// An item code list: `Vec<i64>` (hand, rs/rust) or `PruvOwned<i64>` (rs/llvm).
trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { if b.is_empty() { "-".to_string() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }
fn text(w: &str) -> String { if w == "-" { String::new() } else { unhex(w) } }
fn tf(v: i64) -> String { (if v == 1 { "T" } else if v == 0 { "F" } else { "?" }).to_string() }
fn codes<C: Codes>(c: &C) -> String { c.codes().iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

// the host slice of a packed selection range (`N` for -1)
fn sel(t: &str, r: i64) -> String {
    if r == -1 { return "N".to_string(); }
    let (a, e) = ((r >> 32) as usize, (r & 0xffff_ffff) as usize);
    hex(t[a..e].as_bytes())
}

macro_rules! lanes {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        let i = |k: usize| -> i64 { w[k].parse().unwrap() };
        match w[0] {
            "C" => format!("{},{},{}", $m::menu_text_limit(), $m::human_basis_ms(), $m::link_limit()),
            "H" => tf($m::human_basis_valid(i(1), i(2), i(3), i(4), i(5), i(6), i(7))),
            "L" => {
                let f = |k: usize| -> f64 { w[k].parse().unwrap() };
                tf($m::same_layout(i(1), i(2), i(3), i(4), i(5), i(6), i(7), i(8), f(9), f(10)))
            }
            "W" => tf($m::web_url(&text(w[1]))),
            "K" => tf($m::link_kept(&text(w[1]))),
            "S" => { let t = text(w[1]); sel(&t, $m::selection_range(&t)) }
            "M" => {
                let (link, src, sl) = (text(w[1]), text(w[2]), text(w[4]));
                let has_link = $m::link_kept(&link);
                let link_web = if has_link == 1 { $m::web_url(&link) } else { 0 };
                let has_image: i64 = if w[3] == "I" { 1 } else { 0 };
                let has_image_url = if has_image == 1 { $m::web_url(&src) } else { 0 };
                let has_selection: i64 = if $m::selection_range(&sl) >= 0 { 1 } else { 0 };
                codes(&$m::page_menu_items(has_link, link_web, has_image_url, has_image, has_selection, i(5), i(6), i(7)))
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

fn perf(rounds: usize, cell: &str) {
    let (bytes, sel_calls) = if cell == "M" { (1_000usize, 10_000usize) } else { (100_000usize, 1_000usize) };
    let calls = 10_000usize;
    let sels: &'static [String] = Box::leak(vec![selection(bytes, 0x9E3779B97F4A7C15), selection(bytes, 0x2545F4914F6CDD1D)].into_boxed_slice());
    let links: &'static [String] = Box::leak(vec![link(bytes, 0x9E3779B97F4A7C15), link(bytes, 0x2545F4914F6CDD1D)].into_boxed_slice());
    type F = Box<dyn Fn() -> u64>;
    let lanes: Vec<(&str, F)> = vec![
        ("sel_hand", Box::new(move || (0..sel_calls).map(|r| hand::selection_range(black_box(&sels[r % 2])) as u64).fold(0, u64::wrapping_add))),
        ("sel_pruv", Box::new(move || (0..sel_calls).map(|r| sol::selection_range(black_box(&sels[r % 2])) as u64).fold(0, u64::wrapping_add))),
        ("link_hand", Box::new(move || (0..calls).map(|r| hand::link_kept(black_box(&links[r % 2])) as u64).sum())),
        ("link_pruv", Box::new(move || (0..calls).map(|r| sol::link_kept(black_box(&links[r % 2])) as u64).sum())),
        ("web_hand", Box::new(move || (0..calls).map(|r| hand::web_url(black_box(&links[r % 2])) as u64).sum())),
        ("web_pruv", Box::new(move || (0..calls).map(|r| sol::web_url(black_box(&links[r % 2])) as u64).sum())),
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
            for line in text.lines() { println!("{}\t{}", lanes!(hand, line), lanes!(sol, line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
