#![allow(dead_code, unused_imports)]
// LMAP-CP harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots; OUTIMPL adds the rs/llvm text
// result type (`PruvOwned<u8>`). Encodings as judge.mjs: a text is `~` absent (variant only, the host passes ''), `-`
// '', else the hex of its UTF-8 bytes. E prints only the hex of the text; run.py adds its sha256 (the host side).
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

/// A text result: `String` (hand, rs/rust) or `PruvOwned<u8>` (rs/llvm).
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn text(w: &str) -> String { if w == "~" || w == "-" { String::new() } else { unhex(w) } }

macro_rules! consts {
    ($m:ident) => {
        format!("{},{},{},{},{},{},{}", hex($m::parts_pdfjs().bytes()), hex($m::parts_tesseract().bytes()),
                hex($m::parts_lang_data().bytes()), hex($m::parts_mammoth().bytes()),
                hex($m::parts_read_excel_file().bytes()), hex($m::parts_papaparse().bytes()), $m::extractor_revision())
    };
}

// C | V chunk ocr | E sourceVersion kind variant chunk ocr | K text
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => (consts!(hand), consts!(sol)),
        "V" => {
            let (c, o): (i64, i64) = (w[1].parse().unwrap(), w[2].parse().unwrap());
            (hex(hand::extractor_version(c, o).bytes()), hex(sol::extractor_version(c, o).bytes()))
        }
        "E" => {
            let (sv, kind, variant) = (text(w[1]), text(w[2]), text(w[3]));
            let (c, o): (i64, i64) = (w[4].parse().unwrap(), w[5].parse().unwrap());
            (hex(hand::extract_version_input(&sv, &kind, &variant, c, o).bytes()),
             hex(sol::extract_version_input(&sv, &kind, &variant, c, o).bytes()))
        }
        "K" => {
            let s = text(w[1]);
            (hand::extract_version_ok(&s).to_string(), sol::extract_version_ok(&s).to_string())
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// saved version texts: 64 lower hex (most), 63 / 65 chars, upper-case hex, one non-hex byte
fn versions(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let digits = b"0123456789abcdef";
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        let kind = xs(&mut s) % 8;
        let len = if kind == 1 { 63 } else if kind == 2 { 65 } else { 64 };
        let mut t: Vec<u8> = (0..len).map(|_| digits[(xs(&mut s) % 16) as usize]).collect();
        let at = (xs(&mut s) % len as u64) as usize;
        if kind == 3 { t[at] = t[at].to_ascii_uppercase().max(b'A'); }
        if kind == 4 { t[at] = b'g'; }
        v.push(String::from_utf8(t).unwrap());
    }
    v
}

// extractVersionOf calls: a 64-hex source version, a kind, a variant ('' or a sheet / delimiter name)
fn inputs(n: usize) -> Vec<(String, String, String)> {
    let vs = versions(n);
    let kinds = ["pdf", "docx", "xlsx", "csv", "txt", "md", "image"];
    let variants = ["", "", "", "tab", "comma", "Sheet1.xlsx", "보고서 2026.xlsx"];
    let mut s: u64 = 0xD1B54A32D192ED03;
    vs.into_iter().map(|v| {
        let k = kinds[(xs(&mut s) % kinds.len() as u64) as usize].to_string();
        let r = variants[(xs(&mut s) % variants.len() as u64) as usize].to_string();
        (v, k, r)
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (n, reps) = if cell == "M" { (100usize, 1000usize) } else { (100_000usize, 1usize) };
    let (vs, ins) = (versions(n), inputs(n));
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("ok_hand", Box::new(|| (0..reps).map(|_| {
            black_box(&vs).iter().map(|t| hand::extract_version_ok(t) as u64).sum::<u64>()
        }).sum())),
        ("ok_pruv", Box::new(|| (0..reps).map(|_| {
            black_box(&vs).iter().map(|t| sol::extract_version_ok(t) as u64).sum::<u64>()
        }).sum())),
        ("input_hand", Box::new(|| (0..reps).map(|_| {
            black_box(&ins).iter().map(|(v, k, r)| hand::extract_version_input(v, k, r, 1500, 100).bytes().len() as u64)
                .sum::<u64>()
        }).sum())),
        ("input_pruv", Box::new(|| (0..reps).map(|_| {
            black_box(&ins).iter().map(|(v, k, r)| sol::extract_version_input(v, k, r, 1500, 100).bytes().len() as u64)
                .sum::<u64>()
        }).sum())),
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
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
