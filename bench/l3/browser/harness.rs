#![allow(dead_code, unused_imports)]
// LMAP-L harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. `rasterSide` has no Pruv port (LG-20): its Pruv column
// is `gap`.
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

fn unhex(s: &str) -> String {
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hexarg(w: &[&str], i: usize) -> String { if w[i] == "-" { String::new() } else { unhex(w[i]) } }
fn int(w: &[&str], i: usize) -> i64 { w[i].parse().unwrap() }

const FALLBACK: [&str; 7] = ["none", "session", "doc", "restore", "share", "half", "limit"];
fn problem_name(k: i64) -> &'static str { if k < 0 { "null" } else { FALLBACK[k as usize] } }

// B kind b_session b_doc b_restore b_share m_session m_doc m_restore m_share   (sessions hex, "-" empty)
// M added removed base_lines next_lines
// T op                                                                          (hex)
// S period now_ms
// R value                                                                       (decimal text, read exactly)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "B" => {
            let (bs, ms) = (hexarg(&w, 2), hexarg(&w, 6));
            let (k, bd, br, bh, md, mr, mh) = (int(&w, 1), int(&w, 3), int(&w, 4), int(&w, 5), int(&w, 7), int(&w, 8), int(&w, 9));
            format!("{}|{}", problem_name(hand::problem_test(k, &bs, bd, br, bh, &ms, md, mr, mh)),
                problem_name(sol::problem_test(k, &bs, bd, br, bh, &ms, md, mr, mh)))
        }
        "M" => {
            let (a, r, b, n) = (int(&w, 1), int(&w, 2), int(&w, 3), int(&w, 4));
            format!("{}|{}", hand::mostly_changed(a, r, b, n), sol::mostly_changed(a, r, b, n))
        }
        "T" => {
            let op = hexarg(&w, 1);
            format!("{}|{}", hand::takeover_blocks(&op), sol::takeover_blocks(&op))
        }
        "S" => {
            let (p, now) = (int(&w, 1), int(&w, 2));
            format!("{}|{}", hand::seconds_left(p, now), sol::seconds_left(p, now))
        }
        "R" => {
            let v: f64 = w[1].parse().unwrap();
            format!("{}|gap", hand::raster_side(v))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

struct Problem { kind: i64, bs: &'static str, bd: i64, br: i64, bh: i64, ms: &'static str, md: i64, mr: i64, mh: i64 }

// Mostly usable baselines (same session id, same counters), with a few of each problem.
fn problem_inputs(n: usize) -> Vec<Problem> {
    const S: [&str; 3] = ["3f2b8c1e-6d4a-4b7e-9a01-2c5d7e9f0a13", "3f2b8c1e-6d4a-4b7e-9a01-2c5d7e9f0a14", "local"];
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        let r = xs(&mut s);
        let kind = if r % 16 == 0 { (r >> 4) as i64 % 2 } else { 2 };
        let d = |sh: u32| if (r >> sh) & 15 == 0 { 1 } else { 0 };
        Problem { kind, bs: S[0], bd: 7, br: 3, bh: 2, ms: if (r >> 8) & 15 == 0 { S[1] } else { S[0] },
            md: 7 + d(12), mr: 3 + d(16), mh: 2 + d(20) }
    }).collect()
}

const OPS: [&str; 10] = ["read", "click", "list", "type", "open", "screenshot", "handoff-end", "downloads", "handoff-start", "wait"];

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let ps = problem_inputs(n);
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let nums: Vec<[i64; 4]> = (0..n).map(|_| { let r = xs(&mut s);
        [(r % 4000) as i64, ((r >> 12) % 4000) as i64, ((r >> 24) % 6000) as i64, ((r >> 36) % 6000) as i64] }).collect();
    let ops: Vec<&str> = (0..n).map(|_| OPS[(xs(&mut s) % 10) as usize]).collect();
    let nows: Vec<i64> = (0..n).map(|_| 1_700_000_000_000 + (xs(&mut s) % 100_000_000_000) as i64).collect();
    let lanes: [(&str, &dyn Fn() -> u64); 8] = [
        ("problem_hand", &|| ps.iter().map(|p| hand::problem_test(black_box(p.kind), p.bs, p.bd, p.br, p.bh, p.ms, p.md, p.mr, p.mh) as u64).sum()),
        ("problem_pruv", &|| ps.iter().map(|p| sol::problem_test(black_box(p.kind), p.bs, p.bd, p.br, p.bh, p.ms, p.md, p.mr, p.mh) as u64).sum()),
        ("mostly_hand", &|| nums.iter().map(|x| hand::mostly_changed(black_box(x[0]), x[1], x[2], x[3]) as u64).sum()),
        ("mostly_pruv", &|| nums.iter().map(|x| sol::mostly_changed(black_box(x[0]), x[1], x[2], x[3]) as u64).sum()),
        ("takeover_hand", &|| ops.iter().map(|o| hand::takeover_blocks(black_box(o)) as u64).sum()),
        ("takeover_pruv", &|| ops.iter().map(|o| sol::takeover_blocks(black_box(o)) as u64).sum()),
        ("seconds_hand", &|| nows.iter().enumerate().map(|(i, t)| hand::seconds_left(black_box(15 + (i as i64 % 106)), *t) as u64).sum()),
        ("seconds_pruv", &|| nows.iter().enumerate().map(|(i, t)| sol::seconds_left(black_box(15 + (i as i64 % 106)), *t) as u64).sum()),
    ];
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
