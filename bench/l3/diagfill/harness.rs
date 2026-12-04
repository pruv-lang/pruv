#![allow(dead_code, unused_imports)]
// LMAP-CJ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes (cell M
// or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots. A Pruv `String` / `Vec<i64>` result is a
// std type on rs/rust and a PruvOwned on rs/llvm, read through `Bytes` / `Ints` (run.py fills the OUTIMPL slot on rs/llvm).
// Encodings as judge.mjs: a text is the hex of its UTF-8 bytes (`-` empty); F steps are `<hex stage>:<hex step JSON>`
// joined by `,` (`-` empty).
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

trait Bytes { fn b(&self) -> Vec<u8>; }
impl Bytes for String { fn b(&self) -> Vec<u8> { self.as_bytes().to_vec() } }
trait Ints { fn s(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn s(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(b: &[u8]) -> String { if b.is_empty() { "-".to_string() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }

// The host side of fillDiagnosis, the same for both lanes: map each known step's stage name to its code through the
// port's own stage table (-1 for a name outside it), take the pick, and rebuild the steps as JSON: a picked step as the
// host has it (its JSON text unchanged), a skipped one as `{stage, result: 'skip', detail: ''}` in that key order.
macro_rules! fill {
    ($m:ident, $steps:expr) => {{
        let steps: &Vec<(String, String)> = $steps;
        let n = $m::diagnosis_stage_count();
        let names: Vec<String> = (0..n).map(|i| String::from_utf8($m::diagnosis_stage_at(i).b()).unwrap()).collect();
        let codes: Vec<i64> = steps.iter().map(|(st, _)| names.iter().position(|x| x == st).map_or(-1, |p| p as i64)).collect();
        let pick: Vec<i64> = $m::fill_diagnosis_pick(&codes).s().to_vec();
        let parts: Vec<String> = pick.iter().enumerate().map(|(s, &k)| {
            if k >= 0 { steps[k as usize].1.clone() }
            else { format!("{{\"stage\":\"{}\",\"result\":\"skip\",\"detail\":\"\"}}", names[s]) }
        }).collect();
        format!("[{}]", parts.join(","))
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => (hand::diagnosis_stage_count().to_string(), sol::diagnosis_stage_count().to_string()),
        "A" | "L" | "R" => {
            let i: i64 = w[1].parse().unwrap();
            match w[0] {
                "A" => (hx(&hand::diagnosis_stage_at(i).b()), hx(&sol::diagnosis_stage_at(i).b())),
                "L" => (hx(&hand::diagnosis_label(i).b()), hx(&sol::diagnosis_label(i).b())),
                _ => (hx(&hand::diagnosis_result_label(i).b()), hx(&sol::diagnosis_result_label(i).b())),
            }
        }
        "F" => {
            let steps: Vec<(String, String)> = if w[1] == "-" { Vec::new() } else {
                w[1].split(',').map(|p| { let (a, b) = p.split_once(':').unwrap(); (unhex(a), unhex(b)) }).collect()
            };
            (hx(fill!(hand, &steps).as_bytes()), hx(fill!(sol, &steps).as_bytes()))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// `n` known lists of stage codes, lengths 0-12: empty, all seven in order or shuffled, duplicates, unknown names (-1)
fn lists(n: usize) -> Vec<Vec<i64>> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let l: Vec<i64> = match i % 8 {
            0 => Vec::new(),
            1 => (0..7).collect(),
            2 => { let mut a: Vec<i64> = (0..7).collect(); for j in (1..7).rev() { a.swap(j, (xs(&mut s) % (j as u64 + 1)) as usize); } a }
            _ => {
                let len = (xs(&mut s) % 13) as usize;
                (0..len).map(|_| { let x = xs(&mut s) % 9; if x >= 7 { -1 } else { x as i64 } }).collect()
            }
        };
        v.push(l);
    }
    v
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (ls, reps) = if cell == "M" { (lists(100), 20_000usize) } else { (lists(100_000), 20usize) };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("pick_hand", Box::new(|| (0..reps).map(|_| {
            black_box(&ls).iter().map(|l| { let r = hand::fill_diagnosis_pick(l); r.iter().sum::<i64>() as u64 }).fold(0u64, u64::wrapping_add)
        }).fold(0u64, u64::wrapping_add))),
        ("pick_pruv", Box::new(|| (0..reps).map(|_| {
            black_box(&ls).iter().map(|l| { let r = sol::fill_diagnosis_pick(l); r.s().iter().sum::<i64>() as u64 }).fold(0u64, u64::wrapping_add)
        }).fold(0u64, u64::wrapping_add))),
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
