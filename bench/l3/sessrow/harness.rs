#![allow(dead_code, unused_imports, unused_variables)]
// LMAP-DR harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. The host part (copying the winning stamp out of
// working_since's index) is here, the same for both lanes.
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

// `~` is '', else hex of UTF-8
fn unhex(t: &str) -> String {
    if t == "~" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String {
    if s.is_empty() { return "~".to_string(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
// `0,2,1` or `-` (empty)
fn codes(t: &str) -> Vec<i64> {
    if t == "-" { return Vec::new(); }
    t.split(',').map(|x| x.parse().unwrap()).collect()
}
// `hex,~,hex` or `E` (empty list)
fn texts(t: &str) -> Vec<String> {
    if t == "E" { return Vec::new(); }
    t.split(',').map(unhex).collect()
}
// the host copies the stamp working_since names
fn stamp_of(w: i64, last: &str, cs: &[String], ds: &[String]) -> String {
    let nc = cs.len() as i64;
    match w {
        -1 => "N".to_string(),
        0 => hex(last),
        w if w <= nc => hex(&cs[(w - 1) as usize]),
        w => hex(&ds[(w - 1 - nc) as usize]),
    }
}

// One case on one lane: `$m` the module. Output form as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        let flag = |k: usize| t[k] != "0";
        assert_eq!(t[0], "S");
        let (qh, cst, ckd, cat, dst, dmd, dat) = (codes(t[1]), codes(t[2]), codes(t[3]), texts(t[4]), codes(t[5]), codes(t[6]), texts(t[7]));
        let (lst, lat) = (t[8].parse::<i64>().unwrap(), unhex(t[9]));
        let (ak, ac) = (codes(t[10]), codes(t[11]));
        let (cfp, proj) = (unhex(t[13]), unhex(t[14]));
        let n = $m::row_counts(&qh, &cst, &ckd, &dst, &dmd);
        let w = $m::working_since(lst, &lat, &cst, &cat, &dst, &dat);
        let bits = $m::row_flags(&ak, &ac, flag(12), &cfp, &proj, flag(15), flag(16), flag(17), t[18].parse().unwrap(), flag(19));
        format!("{}|{}|{}|{}|{}|{}|{}|{}", n.queued, n.held, n.compacting as i64, n.summarizing as i64, n.delegating,
            n.delegating_commands, stamp_of(w, &lat, &cat, &dat), bits)
    }};
}

// ---------------------------------------------------------------- perf
// working_since: n/2 compactions + n/2 delegations, 2 of 3 running, ISO stamps that share a 14-byte prefix (one
// compare is ~15-24 bytes); M n = 1,000, L n = 100,000. row_flags: n attention items with no question and no unread
// kind (the walk reaches the end), a made chat folder equal to the project path; M n = 1,000, L n = 100,000.
struct Shape { cs: Vec<i64>, cat: Vec<String>, ds: Vec<i64>, dat: Vec<String>, ak: Vec<i64>, ac: Vec<i64> }

fn stamp(k: usize) -> String {
    let x = (k * 7919) % 86_400_000;
    format!("2026-12-05T{:02}:{:02}:{:02}.{:03}Z", x / 3_600_000, x / 60_000 % 60, x / 1000 % 60, x % 1000)
}

fn shape(n: usize) -> Shape {
    let h = n / 2;
    Shape {
        cs: (0..h).map(|k| if k % 3 == 2 { 1 + (k as i64 % 4) } else { 0 }).collect(),
        cat: (0..h).map(stamp).collect(),
        ds: (0..h).map(|k| if k % 3 == 1 { 1 + (k as i64 % 6) } else { 0 }).collect(),
        dat: (0..h).map(|k| stamp(k + h)).collect(),
        ak: (0..n).map(|k| [0, 4, 6, 7, 8, 9, 10, 11, 12][k % 9]).collect(),
        ac: vec![0; n],
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $s:expr, $calls:expr, $tag:literal) => {{
        let s: &'static Shape = $s;
        let calls: usize = $calls;
        let v: Vec<(String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("since_{}", $tag), calls, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    sum += $m::working_since(black_box(if k % 2 == 0 { 0 } else { 3 }), black_box("2026-12-05T23:59:59.999Z"),
                        &s.cs, &s.cat, &s.ds, &s.dat) as u64;
                }
                sum
            })),
            (format!("flags_{}", $tag), calls, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    sum += $m::row_flags(&s.ak, &s.ac, black_box(true), black_box("/Users/someone/Projects/app"),
                        black_box("/Users/someone/Projects/app"), black_box(true), black_box(k % 2 == 0), true, black_box(1),
                        black_box(false)) as u64;
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, cell: &str) {
    let (n, calls) = match cell {
        "M" => (1_000, 1_000),
        "L" => (100_000, 10),
        _ => panic!("cell M or L"),
    };
    let s: &'static Shape = Box::leak(Box::new(shape(n)));
    // hand and Pruv alternate: since_hand, since_pruv, flags_hand, flags_pruv
    let all: Vec<_> = lanes!(hand, s, calls, "hand").into_iter()
        .zip(lanes!(sol, s, calls, "pruv")).flat_map(|(h, p)| [h, p]).collect();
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
