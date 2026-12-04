#![allow(dead_code, unused_imports)]
// LMAP-CF harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. A case line is `C x<candidate> x<text>..`, each the hex
// of the host-prepared flat text in UTF-8 (the judge makes them). The answer is the index or -1.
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

fn unhex(w: &str) -> String {
    let h = &w[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    assert_eq!(w[0], "C");
    let cand = unhex(w[1]);
    let texts: Vec<String> = w[2..].iter().map(|x| unhex(x)).collect();
    format!("{}|{}", hand::find_similar_memory(&cand, &texts), sol::find_similar_memory(&cand, &texts))
}

// Deterministic perf input: n memories of 20-200 code points, flat (lower-case ASCII letters, digits, Hangul), and a
// candidate set of hits (a slice of a memory), misses and short candidates (< 4 grams).
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
const WORDS: [&str; 16] = ["빌드", "실패", "두번째", "단계", "기억", "후보", "사용자", "한국어", "답변", "설정",
    "build", "step", "memory", "user", "korean", "2026"];

fn memory(s: &mut u64) -> String {
    let want = 20 + pick(s, 181);
    let mut t = String::new();
    while t.chars().count() < want { t.push_str(WORDS[pick(s, WORDS.len())]); }
    t.chars().take(want).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let texts: Vec<String> = (0..n).map(|_| memory(&mut s)).collect();
    let mut cands: Vec<String> = Vec::new();
    for k in 0..4 { let m = &texts[(k * 7919) % n]; cands.push(m.chars().skip(3).take(30).collect()); }
    for _ in 0..3 { cands.push(memory(&mut s).chars().map(|c| if c.is_ascii_lowercase() { 'q' } else { c }).collect()); }
    cands.push("xyz".to_string());
    cands.push("ab".to_string());
    let (t, cs) = (&texts, &cands);
    let lanes: [(&str, &dyn Fn() -> u64); 2] = [
        ("find_hand", &|| cs.iter().map(|c| (hand::find_similar_memory(black_box(c), black_box(t)) + 1) as u64).sum()),
        ("find_pruv", &|| cs.iter().map(|c| (sol::find_similar_memory(black_box(c), black_box(t)) + 1) as u64).sum()),
    ];
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t0 = Instant::now();
            sum = black_box(f());
            times.push(t0.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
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
