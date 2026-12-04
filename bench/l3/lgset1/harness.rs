#![allow(dead_code)]
// LG-SET-1 harness: `perf <rounds>` times each cell with hand and Pruv rounds alternating (hand, pruv, hand, ...),
// prints one json line per lane (median ns per call, allocations per call, the answer).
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

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// `n` words of 4..12 letters drawn from `distinct` stems (a fixed LCG)
fn words(n: usize, distinct: u64) -> Vec<String> {
    let mut x = 0x2545F4914F6CDD1Du64;
    (0..n).map(|_| {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let k = (x >> 33) % distinct;
        format!("w{}_{}", k, &"abcdefgh"[..(k % 8) as usize])
    }).collect()
}

const KEYWORDS: [&str; 48] = ["fn", "let", "mut", "if", "else", "while", "for", "in", "match", "return", "struct", "enum",
    "impl", "trait", "pub", "use", "mod", "const", "static", "type", "where", "as", "break", "continue", "loop", "move",
    "ref", "self", "super", "crate", "true", "false", "async", "await", "dyn", "unsafe", "extern", "requires", "ensures",
    "invariant", "decreases", "inout", "alloc", "assert", "forall", "exists", "result", "old"];

fn perf(rounds: usize) {
    let w = words(200_000, 20_000);
    let kw: Vec<String> = KEYWORDS.iter().map(|s| s.to_string()).collect();
    let mut toks = words(400_000, 5_000);
    for (i, t) in toks.iter_mut().enumerate() { if i % 3 == 0 { *t = KEYWORDS[i % KEYWORDS.len()].to_string(); } }
    let cells: Vec<(&str, Box<dyn Fn() -> i64>, Box<dyn Fn() -> i64>)> = vec![
        ("set_dedupe_i64", Box::new(|| hand::dedupe_i64(black_box(1_000_000), 200_003)),
                           Box::new(|| sol::dedupe_i64(black_box(1_000_000), 200_003))),
        ("set_dedupe_str", Box::new(|| hand::dedupe_words(black_box(&w))), Box::new(|| sol::dedupe_words(black_box(&w)))),
        ("keyword_table", Box::new(|| hand::keyword_hits(black_box(&kw), black_box(&toks))),
                          Box::new(|| sol::keyword_hits(black_box(&kw), black_box(&toks)))),
    ];
    for (name, h, p) in cells.iter() {
        let (ch, cp) = (black_box(h()), black_box(p()));
        let (mut th, mut tp, mut ah, mut ap) = (Vec::new(), Vec::new(), 0u64, 0u64);
        for _ in 0..rounds {
            let a0 = ALLOCS.load(Ordering::Relaxed); let t = Instant::now(); black_box(h());
            th.push(t.elapsed().as_nanos()); ah += ALLOCS.load(Ordering::Relaxed) - a0;
            let a0 = ALLOCS.load(Ordering::Relaxed); let t = Instant::now(); black_box(p());
            tp.push(t.elapsed().as_nanos()); ap += ALLOCS.load(Ordering::Relaxed) - a0;
        }
        let r = rounds as u64;
        println!("{{\"cell\":\"{name}\",\"lane\":\"hand\",\"median_ns\":{},\"allocs_per_call\":{},\"check\":{ch}}}", median(th), ah / r);
        println!("{{\"cell\":\"{name}\",\"lane\":\"pruv\",\"median_ns\":{},\"allocs_per_call\":{},\"check\":{cp}}}", median(tp), ap / r);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    perf(args.get(2).map(|s| s.parse().unwrap()).unwrap_or(15));
}
