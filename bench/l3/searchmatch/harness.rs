#![allow(dead_code, unused_imports)]
// LMAP-X harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@ (everything above the ENTRIES line on rs/llvm) and @TXT@ (the three entries, which
// take or return Vec<String>: the same file on rs/rust, a stub on rs/llvm where they wait, so TXT_WAIT is true).
// The hand Rust is @HAND@. Words are hex UTF-8, a pathMatchScore result is the hex of its f64 bits.
#[path = "@SOL@"] mod sol;
#[path = "@TXT@"] mod txt;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const TXT_WAIT: bool = @TXTWAIT@;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

// `-` is the empty word
fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn words(v: Vec<String>) -> String {
    let mut out = String::from("W");
    for (k, w) in v.iter().enumerate() {
        if k > 0 { out.push(','); }
        out.push_str(&hx(w));
    }
    out
}
fn bits(x: f64) -> String { format!("{:016x}", x.to_bits()) }

// T hex            searchTokens(query)
// M hex hex*       matchScore(tokens, text): the text, then the tokens
// P hex hex*       pathMatchScore(tokens, path): the path, then the tokens
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = unhex(w[1]);
    let toks: Vec<String> = w[2..].iter().map(|x| unhex(x)).collect();
    let (h, p) = match w[0] {
        "T" => (words(hand::search_tokens(&t)), if TXT_WAIT { "wait".into() } else { words(txt::search_tokens(&t)) }),
        "M" => (hand::match_score(&toks, &t).to_string(),
                if TXT_WAIT { "wait".into() } else { txt::match_score(&toks, &t).to_string() }),
        "P" => (bits(hand::path_match_score(&toks, &t)),
                if TXT_WAIT { "wait".into() } else { bits(txt::path_match_score(&toks, &t)) }),
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const SYL: [&str; 16] = ["설", "정", "패", "치", "닭", "기", "검", "색", "대", "화", "파", "일", "목", "록", "값", "삶"];
const WORD: [&str; 12] = ["src", "logic", "Search", "match", "lair", "docs", "README", "panel", "index", "test", "ui", "notes"];

// n paths (long: 6..14 folders, Korean and ASCII names) and n token lists (1..12 tokens: substrings, choseong, scattered)
struct Inputs { paths: Vec<String>, tokens: Vec<Vec<String>>, query: Vec<String> }

fn inputs(n: usize) -> Inputs {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut it = Inputs { paths: vec![], tokens: vec![], query: vec![] };
    for _ in 0..n {
        let r = xs(&mut s);
        let mut p = String::new();
        for d in 0..(6 + r % 9) {
            p.push('/');
            let q = xs(&mut s);
            if q % 3 == 0 {
                for j in 0..(1 + q % 4) { p.push_str(SYL[((q >> (4 * j + 8)) % 16) as usize]); }
            } else {
                p.push_str(WORD[((q >> 8) % 12) as usize]);
                if d % 2 == 1 { p.push('-'); p.push_str(WORD[((q >> 16) % 12) as usize]); }
            }
        }
        p.push_str(".md");
        let mut toks = vec![];
        for _ in 0..(1 + r % 12) {
            let q = xs(&mut s);
            toks.push(match q % 5 {
                0 => WORD[((q >> 8) % 12) as usize].to_lowercase(),
                1 => "ㅅㅈ".into(),
                2 => "팿".into(),
                3 => "slm".into(),
                _ => SYL[((q >> 8) % 16) as usize].into(),
            });
        }
        let mut cut = p.len().min(40);
        while !p.is_char_boundary(cut) { cut -= 1; }
        it.query.push(toks.join(" ").to_uppercase() + "  \t" + &p[..cut]);
        it.tokens.push(toks);
        it.paths.push(p);
    }
    it
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("match_hand", Box::new(|| (0..n).map(|i| hand::match_score(black_box(&it.tokens[i]), &it.paths[i]) as u64).sum())),
        ("path_hand", Box::new(|| (0..n).map(|i| hand::path_match_score(black_box(&it.tokens[i]), &it.paths[i]).to_bits() >> 40).sum())),
        ("tokens_hand", Box::new(|| (0..n).map(|i| hand::search_tokens(black_box(&it.query[i])).len() as u64).sum())),
    ];
    if !TXT_WAIT {
        lanes.push(("match_pruv", Box::new(|| (0..n).map(|i| txt::match_score(black_box(&it.tokens[i]), &it.paths[i]) as u64).sum())));
        lanes.push(("path_pruv", Box::new(|| (0..n).map(|i| txt::path_match_score(black_box(&it.tokens[i]), &it.paths[i]).to_bits() >> 40).sum())));
        lanes.push(("tokens_pruv", Box::new(|| (0..n).map(|i| txt::search_tokens(black_box(&it.query[i])).len() as u64).sum())));
    }
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / n as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
