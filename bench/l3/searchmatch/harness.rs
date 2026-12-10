#![allow(dead_code, unused_imports)]
// LMAP-X harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n> <what> <lane>` times one
// lane of one entry. The compiled Pruv module is @SOL@, the hand Rust @HAND@. Words are hex UTF-8, a pathMatchScore
// result is the hex of its f64 bits; the TS -1 is how a case line writes `None`.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static CUR: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let c = CUR.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(c, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { CUR.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        if n >= l.size() {
            let c = CUR.fetch_add((n - l.size()) as u64, Ordering::Relaxed) + (n - l.size()) as u64;
            PEAK.fetch_max(c, Ordering::Relaxed);
        } else {
            CUR.fetch_sub((l.size() - n) as u64, Ordering::Relaxed);
        }
        System.realloc(p, l, n)
    }
}
extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
/// ru_maxrss as the OS reports it (KiB on Linux, bytes on macOS)
fn max_rss_raw() -> i64 { let mut u = [0i64; 18]; unsafe { getrusage(0, &mut u); } u[4] }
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
fn score(x: Option<i64>) -> String { x.unwrap_or(-1).to_string() }
fn bits(x: Option<f64>) -> String { format!("{:016x}", x.unwrap_or(-1.0).to_bits()) }

// T hex            searchTokens(query)
// M hex hex*       matchScore(tokens, text): the text, then the tokens
// P hex hex*       pathMatchScore(tokens, path): the path, then the tokens
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = unhex(w[1]);
    let toks: Vec<String> = w[2..].iter().map(|x| unhex(x)).collect();
    let (h, p) = match w[0] {
        "T" => (words(hand::search_tokens(&t)), words(sol::search_tokens(&t))),
        "M" => (score(hand::match_score(&toks, &t)), score(sol::match_score(&toks, &t))),
        "P" => (bits(hand::path_match_score(&toks, &t)), bits(sol::path_match_score(&toks, &t))),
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

fn perf(rounds: usize, n: usize, what: &str, lane: &str) {
    let it = inputs(n);
    let mt = |f: Option<i64>| f.unwrap_or(-1) as u64;
    let pt = |f: Option<f64>| f.unwrap_or(-1.0).to_bits() >> 40;
    let f: Box<dyn Fn() -> u64 + '_> = match (what, lane) {
        ("match", "hand") => Box::new(|| (0..n).map(|i| mt(hand::match_score(black_box(&it.tokens[i]), &it.paths[i]))).sum()),
        ("match", "pruv") => Box::new(|| (0..n).map(|i| mt(sol::match_score(black_box(&it.tokens[i]), &it.paths[i]))).sum()),
        ("path", "hand") => Box::new(|| (0..n).map(|i| pt(hand::path_match_score(black_box(&it.tokens[i]), &it.paths[i]))).sum()),
        ("path", "pruv") => Box::new(|| (0..n).map(|i| pt(sol::path_match_score(black_box(&it.tokens[i]), &it.paths[i]))).sum()),
        ("tokens", "hand") => Box::new(|| (0..n).map(|i| hand::search_tokens(black_box(&it.query[i])).len() as u64).sum()),
        ("tokens", "pruv") => Box::new(|| (0..n).map(|i| sol::search_tokens(black_box(&it.query[i])).len() as u64).sum()),
        _ => panic!("bad lane {what} {lane}"),
    };
    black_box(f());
    let mut times = Vec::with_capacity(rounds);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let base = CUR.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let mut sum = 0;
    for _ in 0..rounds {
        let t = Instant::now();
        sum = black_box(f());
        times.push(t.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
    let peak = PEAK.load(Ordering::Relaxed) - base;
    let m = median(times);
    println!("{{\"median_ns\":{m},\"allocs_per_round\":{allocs},\"peak_heap_bytes\":{peak},\"max_rss_raw\":{},\"check\":{sum}}}",
        max_rss_raw());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4], &args[5]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> <what> <lane>"),
    }
}
