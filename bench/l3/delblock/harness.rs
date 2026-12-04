#![allow(dead_code, unused_imports, unused_variables)]
// LMAP-DT harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods.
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

// `0,2,1` or `-` (empty)
fn codes(t: &str) -> Vec<i64> {
    if t == "-" { return Vec::new(); }
    t.split(',').map(|x| x.parse().unwrap()).collect()
}

// `<hex>,<hex>` (`_` an empty id) or `-` (no attachments)
fn ids(t: &str) -> Vec<String> {
    if t == "-" { return Vec::new(); }
    t.split(',').map(|h| {
        if h == "_" { return String::new(); }
        let b: Vec<u8> = (0..h.len()).step_by(2).map(|k| u8::from_str_radix(&h[k..k + 2], 16).unwrap()).collect();
        String::from_utf8(b).unwrap()
    }).collect()
}

fn enc(v: &[i64]) -> String {
    if v.is_empty() { return "-".into(); }
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

// One case on one lane: `$m` the module. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        let n = |k: usize| -> i64 { t[k].parse().unwrap() };
        match t[0] {
            "D" => $m::delete_block(n(1), n(2), n(3), &codes(t[4]), &codes(t[5]), &codes(t[6]), n(7), &codes(t[8]),
                                    &codes(t[9]), n(10), n(11)).to_string(),
            "F" => enc($m::kept_files(&ids(t[1]), &codes(t[2])).as_slice()),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// delete_block: no flag set, `n` compactions none running, `n` turns with only the last one running (every call walks
// both lists to the end), M 1,000 x 1,000 calls, L 100,000 x 100 calls.
// kept_files: `n` attachments, ids `File-<k mod n/2>.PNG` in mixed case (every id has upper-case bytes, each lower-case
// key seen about twice), 3 of 4 copy mode; M 1,000 x 1,000 calls, L 100,000 x 10 calls.
struct Shape { comp: Vec<i64>, restart: Vec<i64>, kind: Vec<i64>, turns: Vec<i64>, delegs: Vec<i64>, ids: Vec<String>, copy: Vec<i64> }

fn shape(n: usize) -> Shape {
    Shape {
        comp: (0..n).map(|k| 1 + (k as i64 % 4)).collect(),
        restart: (0..n).map(|k| (k % 2) as i64).collect(),
        kind: (0..n).map(|k| (k % 3 == 0) as i64).collect(),
        turns: (0..n).map(|k| if k + 1 == n { 1 } else { 3 + (k as i64 % 4) }).collect(),
        delegs: (0..8).map(|k| 1 + k % 6).collect(),
        ids: (0..n).map(|k| {
            let s = format!("File-{}.png", k % (n / 2));
            if k % 2 == 0 { s.to_uppercase() } else { s.replace("png", "PNG") }
        }).collect(),
        copy: (0..n).map(|k| (k % 4 != 3) as i64).collect(),
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $s:expr, $calls:expr, $fcalls:expr, $tag:literal) => {{
        let s: &'static Shape = $s;
        let calls: usize = $calls;
        let fcalls: usize = $fcalls;
        let v: Vec<(String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("block_{}", $tag), calls, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    sum += $m::delete_block(0, 0, black_box(0), &s.comp, &s.restart, &s.kind, black_box((k % 1) as i64),
                                            &s.turns, &s.delegs, 0, black_box(0)) as u64;
                }
                sum
            })),
            (format!("kept_{}", $tag), fcalls, Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..fcalls {
                    let k = $m::kept_files(black_box(&s.ids), black_box(&s.copy));
                    let r = k.as_slice();
                    sum += r.len() as u64 + r[r.len() - 1] as u64;
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, cell: &str) {
    let (n, calls, fcalls) = match cell {
        "M" => (1_000, 1_000, 1_000),
        "L" => (100_000, 100, 10),
        _ => panic!("cell M or L"),
    };
    let s: &'static Shape = Box::leak(Box::new(shape(n)));
    // hand and Pruv alternate per lane
    let all: Vec<_> = lanes!(hand, s, calls, fcalls, "hand").into_iter()
        .zip(lanes!(sol, s, calls, fcalls, "pruv")).flat_map(|(h, p)| [h, p]).collect();
    for (name, calls, f) in all.iter() {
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
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / *calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
