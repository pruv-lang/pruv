#![allow(dead_code, unused_imports)]
// LMAP-K harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@.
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
fn num(w: &[&str], i: usize) -> i64 { w[i].parse().unwrap() }
fn flag(w: &[&str], i: usize) -> bool { w[i] == "1" }
fn b(x: bool) -> &'static str { if x { "true" } else { "false" } }

// F code route step trusted first   (code 0 missing, 1 null, 2 set; route 0 local, 1 remote)
// N has_max max has_started started
// R kind auto_resume on_limit overload
// C code text                       (text hex, "-" empty)
// B has_a a_session a_budget has_b b_session b_budget
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "F" => {
            let (c, r, s, t, f) = (num(&w, 1), num(&w, 2), num(&w, 3), flag(&w, 4), flag(&w, 5));
            format!("{}|{}", hand::first_run_test(c, r, s, t, f), sol::first_run_test(c, r, s, t, f))
        }
        "N" => {
            let (hm, m, hs, s) = (flag(&w, 1), num(&w, 2), flag(&w, 3), num(&w, 4));
            format!("{}|{}", b(hand::runs_test(hm, m, hs, s)), b(sol::runs_test(hm, m, hs, s)))
        }
        "R" => {
            let (k, a, l, o) = (num(&w, 1), flag(&w, 2), num(&w, 3), flag(&w, 4));
            format!("{}|{}", b(hand::recovery_test(k, a, l, o)), b(sol::recovery_test(k, a, l, o)))
        }
        "C" => {
            let (c, t) = (num(&w, 1), hexarg(&w, 2));
            format!("{}|{}", hand::codex_test(c, &t), sol::codex_test(c, &t))
        }
        "B" => {
            let (ha, as_, ab, hb, bs, bb) = (flag(&w, 1), hexarg(&w, 2), hexarg(&w, 3), flag(&w, 4), hexarg(&w, 5), hexarg(&w, 6));
            format!("{}|{}", b(hand::budget_test(ha, &as_, &ab, hb, &bs, &bb)), b(sol::budget_test(ha, &as_, &ab, hb, &bs, &bb)))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// Scalar flags: first-run, runs, recovery on xorshift codes (no allocation in either lane).
fn flags_inputs(n: usize) -> Vec<u64> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| xs(&mut s)).collect()
}

// Budget refs: pairs of ids drawn from a small pool so that about half compare equal (the drivers allocate the
// owned Strings in both lanes; LG-4 note in README.md).
fn budget_inputs(n: usize) -> Vec<(bool, usize, usize, bool, usize, usize)> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    (0..n).map(|_| {
        let r = xs(&mut s);
        (r & 0xf != 0, (r >> 4) as usize % 4, (r >> 8) as usize % 4, r & 0xf0 != 0, (r >> 12) as usize % 4, (r >> 16) as usize % 4)
    }).collect()
}
const SESS: [&str; 4] = ["sess-0001-aaaa", "sess-0001-aaab", "sess-0002-aaaa", "s"];
const BUDG: [&str; 4] = ["budget-main", "budget-mail", "budget-main-2", ""];

macro_rules! flags_lane {
    ($m:ident, $ins:expr) => {
        $ins.iter().map(|&r| {
            let r = black_box(r);
            $m::first_run_test((r % 3) as i64, ((r >> 2) & 1) as i64, ((r >> 3) % 5) as i64 - 1, r & 0x100 != 0, r & 0x200 != 0) as u64
                + $m::runs_test(r & 0x400 != 0, ((r >> 12) % 5) as i64, r & 0x800 != 0, ((r >> 20) % 7) as i64) as u64
                + $m::recovery_test(((r >> 24) % 5) as i64, r & 0x1000 != 0, ((r >> 28) % 3) as i64, r & 0x2000 != 0) as u64
        }).sum::<u64>()
    };
}
macro_rules! budget_lane {
    ($m:ident, $ins:expr) => {
        $ins.iter().map(|&(ha, a1, a2, hb, b1, b2)| {
            $m::budget_test(black_box(ha), SESS[a1], BUDG[a2], hb, SESS[b1], BUDG[b2]) as u64
        }).sum::<u64>()
    };
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let fi = flags_inputs(n);
    let bi = budget_inputs(n);
    let lanes: [(&str, &dyn Fn() -> u64); 4] = [
        ("flags_hand", &|| flags_lane!(hand, fi)),
        ("flags_pruv", &|| flags_lane!(sol, fi)),
        ("budget_hand", &|| budget_lane!(hand, bi)),
        ("budget_pruv", &|| budget_lane!(sol, bi)),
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
