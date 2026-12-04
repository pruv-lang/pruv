#![allow(dead_code, unused_imports, unused_variables)]
// LMAP-CZ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. rs/llvm has no struct-with-String entry result
// (LGRECOUT-L1), so run.py fills @CW@ with the child_wait call on rs/rust and with `skip` on rs/llvm (the `D` case runs
// the three field entries on both).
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

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
// The owned text result on a lane as bytes (`String` on rs/rust and hand, `PruvOwned<u8>` on rs/llvm; @OUTIMPL@ adds it).
trait Bytes { fn bytes_of(&self) -> &[u8]; }
impl Bytes for String { fn bytes_of(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn hex_b(b: &[u8]) -> String {
    if b.is_empty() { return "-".to_string(); }
    b.iter().map(|b| format!("{b:02x}")).collect()
}
// `0,2,1` or `-` (empty)
fn codes(t: &str) -> Vec<i64> {
    if t == "-" { return Vec::new(); }
    t.split(',').map(|x| x.parse().unwrap()).collect()
}
// `N` (None) or `S<hex>`
fn title(t: &str) -> Option<String> {
    if t == "N" { None } else { Some(unhex(&t[1..])) }
}

// One case on one lane: `$m` the module. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        let flag = |k: usize| t[k] != "0";
        match t[0] {
            "L" => $m::running_limit_of(if flag(1) { Some(t[2].parse().unwrap()) } else { None }).to_string(),
            "Q" => ($m::has_open_question(flag(1), t[2].parse().unwrap()) as i64).to_string(),
            "W" => ($m::has_open_wait(&codes(t[1])) as i64).to_string(),
            "I" => ($m::is_idle(flag(1), t[2].parse().unwrap(), &codes(t[3]), &codes(t[4]), &codes(t[5]), &codes(t[6]),
                &codes(t[7]), &codes(t[8]), flag(9), flag(10)) as i64).to_string(),
            "C" => {
                let (parent, ttl) = (unhex(t[1]), title(t[2]));
                let r: String = @CW@;
                r
            }
            "D" => {
                let (parent, ttl) = (unhex(t[1]), title(t[2]));
                format!("{}|{}|{}", hex_b($m::child_wait_session_id(&parent).bytes_of()),
                    hex_b($m::child_wait_title(&parent, &ttl).bytes_of()), $m::child_wait_children() as i64)
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// is_idle: one idle session shape (every loop scans to the end), M 50 turns / 20 queue / 20 delegations, L 2,000 / 500 / 500.
// child_wait: titles 0..200 bytes (ASCII words, some edge spaces, some non-ASCII), 10% blank (whitespace only).
struct Idle { waits: Vec<i64>, queue: Vec<i64>, ds: Vec<i64>, dor: Vec<i64>, plan: Vec<i64>, turn: Vec<i64> }

fn idle_shape(turns: usize, queue: usize, deleg: usize) -> Idle {
    Idle {
        waits: vec![1, 2, 1],
        queue: (0..queue).map(|_| 1).collect(),
        ds: (0..deleg).map(|k| if k % 3 == 0 { 0 } else { 1 + (k as i64 % 6) }).collect(),
        dor: (0..deleg).map(|k| if k % 3 == 0 { 1 } else { (k as i64 % 3) - 1 }).collect(),
        plan: (0..turns).map(|k| if k % 4 == 0 { 1 + (k as i64 % 3) } else { -1 }).collect(),
        turn: (0..turns).map(|k| [3, 4, 5, 0, 2, 6][k % 6]).collect(),
    }
}

fn titles(n: usize) -> Vec<Option<String>> {
    (0..n).map(|k| {
        if k % 10 == 9 { return Some([" ", "\t \u{3000}", "", "\u{feff}\n"][k / 10 % 4].to_string()); }
        if k % 37 == 5 { return None; }
        let len = (k * 7919) % 201;
        let mut s = String::new();
        if k % 5 == 0 { s.push_str("  "); }
        while s.len() < len { s.push_str(if k % 3 == 0 { "하위 대화 " } else { "sub task " }); }
        while s.len() > len { s.pop(); }
        if k % 7 == 0 { s.push('\u{a0}'); }
        Some(s)
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $idle:expr, $icalls:expr, $titles:expr, $tag:literal) => {{
        let s: &'static Idle = $idle;
        let icalls: usize = $icalls;
        let tl: &'static Vec<Option<String>> = $titles;
        let v: Vec<(String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("idle_{}", $tag), icalls, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..icalls {
                    sum += $m::is_idle(black_box(false), black_box(0), &s.waits, &s.queue, &s.ds, &s.dor, &s.plan, &s.turn,
                        black_box(k % 1000 == 999), black_box(false)) as u64;
                }
                sum
            })),
            (format!("cwait_{}", $tag), tl.len(), Box::new(move || {
                let mut sum = 0u64;
                for t in tl.iter() {
                    sum += $m::child_wait_title(black_box("sess-0123456789abcdef"), t).bytes_of().len() as u64;
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, cell: &str) {
    let (shape, icalls, tcalls) = match cell {
        "M" => (idle_shape(50, 20, 20), 10_000, 10_000),
        "L" => (idle_shape(2_000, 500, 500), 100_000, 1_000_000),
        _ => panic!("cell M or L"),
    };
    let idle: &'static Idle = Box::leak(Box::new(shape));
    let tl: &'static Vec<Option<String>> = Box::leak(Box::new(titles(tcalls)));
    // hand and Pruv alternate: idle_hand, idle_pruv, cwait_hand, cwait_pruv
    let all: Vec<_> = lanes!(hand, idle, icalls, tl, "hand").into_iter()
        .zip(lanes!(sol, idle, icalls, tl, "pruv")).flat_map(|(h, p)| [h, p]).collect();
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
