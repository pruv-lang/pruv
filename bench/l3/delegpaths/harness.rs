#![allow(dead_code, unused_imports)]
// LMAP-CS harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm String result type. Encodings as judge.mjs: O `<ok>|<list>`
// (a list is `k` + hex per part joined by `,`, `-` when empty), I `0|1`, C the hex of the result (`-` empty).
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

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn hx(s: &[u8]) -> String { if s.is_empty() { "-".to_string() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }
fn lst(v: &[String]) -> String {
    if v.is_empty() { return "-".to_string(); }
    v.iter().map(|s| format!("k{}", s.bytes().map(|b| format!("{b:02x}")).collect::<String>())).collect::<Vec<_>>().join(",")
}

// O path win | I path scope win | C text max
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = unhex(w[1]);
    let (h, p) = match w[0] {
        "O" => {
            let win = w[2] == "1";
            (format!("{}|{}", hand::safe_parts_ok(&t, win) as u8, lst(&hand::safe_parts(&t, win))),
             format!("{}|{}", sol::safe_parts_ok(&t, win) as u8, lst(&sol::safe_parts(&t, win))))
        }
        "I" => {
            let (s, win) = (unhex(w[2]), w[3] == "1");
            ((hand::in_scope(&t, &s, win) as u8).to_string(), (sol::in_scope(&t, &s, win) as u8).to_string())
        }
        "C" => {
            let max: i64 = w[2].parse().unwrap();
            (hx(hand::clip_text(&t, max).text()), hx(sol::clip_text(&t, max).text()))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// M: 20 parts of 16 bytes (ASCII, a few Korean); L: one path of 4,096 UTF-16 units (16-byte parts, Korean and emoji)
fn path_of(m: bool) -> String {
    let mut s: u64 = 0x5EED_1234_ABCD_0001;
    let words = ["src", "backend", "store", "data", "한글", "file", "x.ts", "😀"];
    let mut t = String::new();
    let mut units = 0usize;
    let mut parts = 0usize;
    loop {
        let mut p = String::new();
        while p.len() < 16 { p.push_str(words[(xs(&mut s) % words.len() as u64) as usize]); }
        let u = p.encode_utf16().count() + if t.is_empty() { 0 } else { 1 };
        if (m && parts == 20) || (!m && units + u > 4096) { break; }
        if !t.is_empty() { t.push('/'); }
        t.push_str(&p);
        units += u;
        parts += 1;
    }
    if !m { while units < 4096 { t.push('a'); units += 1; } }
    t
}

// ASCII + Korean + emoji text of about `n` bytes
fn text_of(n: usize) -> String {
    let mut s: u64 = 0xC0DE_F00D_0000_0007;
    let words = ["plain words ", "한글 문장 ", "😀 ", "a, b. ", "값은 x + 1 ", "\n"];
    let mut t = String::new();
    while t.len() < n { t.push_str(words[(xs(&mut s) % words.len() as u64) as usize]); }
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// parts / ok / scope: 10,000 calls per round on the M or L path; clip: M 1 KB x 10,000, L 1 MB x 10 per round,
// cut at half its UTF-16 units
fn perf(rounds: usize, cell: &str) {
    let m = cell == "M";
    let path = path_of(m);
    let scope: String = path.split('/').take(3).collect::<Vec<_>>().join("/");
    let text = text_of(if m { 1024 } else { 1 << 20 });
    let half = (text.encode_utf16().count() / 2) as i64;
    let cr = if m { 10_000usize } else { 10 };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("parts_hand", Box::new(|| (0..10_000).map(|_| hand::safe_parts(black_box(&path), false).len() as u64).sum())),
        ("parts_pruv", Box::new(|| (0..10_000).map(|_| sol::safe_parts(black_box(&path), false).len() as u64).sum())),
        ("ok_hand", Box::new(|| (0..10_000).map(|_| hand::safe_parts_ok(black_box(&path), true) as u64).sum())),
        ("ok_pruv", Box::new(|| (0..10_000).map(|_| sol::safe_parts_ok(black_box(&path), true) as u64).sum())),
        ("scope_hand", Box::new(|| (0..10_000).map(|_| hand::in_scope(black_box(&path), black_box(&scope), false) as u64).sum())),
        ("scope_pruv", Box::new(|| (0..10_000).map(|_| sol::in_scope(black_box(&path), black_box(&scope), false) as u64).sum())),
        ("clip_hand", Box::new(|| (0..cr).map(|_| hand::clip_text(black_box(&text), half).len() as u64).sum())),
        ("clip_pruv", Box::new(|| (0..cr).map(|_| sol::clip_text(black_box(&text), half).len() as u64).sum())),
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
            let (name, md, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{md},\"allocs_per_round\":{al},\"check\":{sum}}}");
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
