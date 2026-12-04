#![allow(dead_code, unused_imports)]
// LMAP-CU harness: `cases <file>` prints `<hand>\t<pruv>` per flat case line (`N` for None, else `S` + the hex of the
// text); `perf <rounds> <cell> <file>` times both lanes over the generated chains of <file> (cell M = 10,000 calls,
// L = 1,000,000 calls). The compiled Pruv module and hand Rust are the SOL / HAND path slots; OUTIMPL adds the rs/llvm
// text result type when it is not `String`. Flat lines as judge.mjs writes them (the host part is judge.mjs `flatten`).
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

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn text(w: &str) -> String { if w == "-" { String::new() } else { unhex(w) } }
fn bits(w: &str) -> Vec<bool> { w.bytes().map(|b| b == b'1').collect() }
fn show<T: Bytes>(r: Option<T>) -> String { match r { None => "N".to_string(), Some(t) => format!("S{}", hex(t.bytes())) } }

struct Flat { levels: i64, obj: Vec<bool>, codes: Vec<String>, hi: Vec<bool>, aok: Vec<bool>, avals: Vec<String> }

// `<levels> <obj_ok> <codes> <has_inner> <arg_ok> <arg_vals>`
fn flat(line: &str) -> Flat {
    let w: Vec<&str> = line.split(' ').collect();
    assert_eq!(w.len(), 6, "bad case {line}");
    Flat { levels: w[0].parse().unwrap(), obj: bits(w[1]), codes: w[2].split(',').map(text).collect(), hi: bits(w[3]),
           aok: bits(w[4]), avals: w[5].split(',').map(text).collect() }
}

fn hand_call(f: &Flat) -> Option<String> { hand::update_why_text(f.levels, &f.obj, &f.codes, &f.hi, &f.aok, &f.avals) }
fn sol_call(f: &Flat) -> String { show(sol::update_why_text(f.levels, &f.obj, &f.codes, &f.hi, &f.aok, &f.avals)) }

fn case(line: &str) -> String {
    let f = flat(line);
    format!("{}\t{}", show(hand_call(&f)), sol_call(&f))
}

// ---------------------------------------------------------------- perf
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn len_of<T: Bytes>(r: Option<T>) -> u64 { match r { None => 1, Some(t) => t.bytes().len() as u64 } }

fn perf(rounds: usize, cell: &str, file: &str) {
    let pool: Vec<Flat> = std::fs::read_to_string(file).unwrap().lines().map(flat).collect();
    let pool: &'static Vec<Flat> = Box::leak(Box::new(pool));
    let calls: usize = if cell == "M" { 10_000 } else { 1_000_000 };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("why_hand", Box::new(move || (0..calls).map(|i| {
            let f = black_box(&pool[i % pool.len()]);
            len_of(hand::update_why_text(f.levels, &f.obj, &f.codes, &f.hi, &f.aok, &f.avals))
        }).sum())),
        ("why_pruv", Box::new(move || (0..calls).map(|i| {
            let f = black_box(&pool[i % pool.len()]);
            len_of(sol::update_why_text(f.levels, &f.obj, &f.codes, &f.hi, &f.aok, &f.avals))
        }).sum())),
    ];
    // the hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    let mut times = [Vec::new(), Vec::new()];
    let mut allocs = [0u64, 0u64];
    let mut sums = [0u64, 0u64];
    for j in 0..2 { black_box((lanes[j].1)()); }
    for r in 0..rounds {
        for o in 0..2 {
            let j = (r + o) % 2;
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            sums[j] = black_box((lanes[j].1)());
            times[j].push(t.elapsed().as_nanos());
            allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
        }
    }
    for j in 0..2 {
        let (name, m, al, sum) = (lanes[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{sum}}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L> <file>"),
    }
}
