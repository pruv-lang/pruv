#![allow(dead_code, unused_imports, unused_macros)]
// `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes (decide M = 10,000 calls,
// L = 1,000,000 calls, tiny = one call); `mem <cell> <hand|pruv>` prints the allocations and peak heap of one pass.
// Rows as judge.mjs: `D <stage> <from> <to> <app> <bits>`, stage 0..9 in Stage order or `x` (not a JobStage: `None`),
// texts are the hex of their UTF-8 bytes (`-` empty). The result prints as 0 none .. 4 handoff. Packets live only here.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

macro_rules! stage {
    ($m:ident, $k:expr) => {
        match $k {
            None => None,
            Some(0) => Some($m::Stage::Downloaded),
            Some(1) => Some($m::Stage::Verified),
            Some(2) => Some($m::Stage::HelperStarted),
            Some(3) => Some($m::Stage::WaitingExit),
            Some(4) => Some($m::Stage::Swapped),
            Some(5) => Some($m::Stage::Launched),
            Some(6) => Some($m::Stage::Healthy),
            Some(7) => Some($m::Stage::RolledBack),
            Some(8) => Some($m::Stage::Held),
            Some(9) => Some($m::Stage::Failed),
            Some(k) => panic!("bad stage {k}"),
        }
    };
}

macro_rules! facts {
    ($m:ident, $b:expr) => {{
        let b: [bool; 6] = $b;
        $m::Facts { result_for_job: b[0], steps: $m::MoveSteps { back_begin: b[1], new_moving: b[2], new_moved: b[3] },
                    fail_mark: b[4], swap_mark_matches: b[5] }
    }};
}

macro_rules! code {
    ($m:ident, $d:expr) => {
        match $d {
            $m::Decision::Nothing => 0u64,
            $m::Decision::Hold => 1,
            $m::Decision::Watch => 2,
            $m::Decision::Finish => 3,
            $m::Decision::Handoff => 4,
        }
    };
}

struct Fact<S> { stage: Option<S>, from: String, to: String, app: String, b: [bool; 6] }

macro_rules! decide {
    ($m:ident, $f:expr) => {{
        let f = $f;
        $m::decide(f.stage, &f.from, &f.to, &f.app, facts!($m, f.b))
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    assert_eq!(w[0], "D", "bad case {line}");
    let bits: Vec<bool> = w[5].bytes().map(|c| c == b'1').collect();
    let b: [bool; 6] = [bits[0], bits[1], bits[2], bits[3], bits[4], bits[5]];
    let k: Option<u8> = if w[1] == "x" { None } else { Some(w[1].parse().unwrap()) };
    let (from, to, app) = (unhex(w[2]), unhex(w[3]), unhex(w[4]));
    // the core is also checked against hand directly on the same bools (a mismatch shows as `core!`)
    let (isf, ist) = (app == from, app == to);
    let ch = code!(hand, hand::decide_core(stage!(hand, k), isf, ist, facts!(hand, b)));
    let cp = code!(sol, sol::decide_core(stage!(sol, k), isf, ist, facts!(sol, b)));
    let h = code!(hand, hand::decide(stage!(hand, k), &from, &to, &app, facts!(hand, b)));
    let p = code!(sol, sol::decide(stage!(sol, k), &from, &to, &app, facts!(sol, b)));
    format!("{h}\t{}", if cp == ch { p.to_string() } else { format!("core!{cp}/{ch}") })
}

// ---------------------------------------------------------------- perf (smoke)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

fn build(s: &mut u64, n: usize) -> String {
    let d = b"0123456789abcdef";
    let mut t = String::from("2026.12.");
    while t.len() < n { t.push(d[(xs(s) % 16) as usize] as char); }
    t
}

// `n` facts: every stage, builds of 16 or 64 bytes; app equal to from, to, both (from == to) or neither; a near-miss app
// differs only in its last byte
fn rows(n: usize) -> Vec<Fact<u8>> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let len = if xs(&mut s) % 2 == 0 { 16 } else { 64 };
        let from = build(&mut s, len);
        let to = if xs(&mut s) % 8 == 0 { from.clone() } else { build(&mut s, len) };
        let app = match xs(&mut s) % 4 {
            0 => from.clone(),
            1 => to.clone(),
            2 => { let mut a = to.clone(); a.pop(); a.push('z'); a }
            _ => build(&mut s, len),
        };
        let r = xs(&mut s);
        v.push(Fact { stage: Some((i % 10) as u8), from, to, app,
                      b: [r & 1 != 0, r & 2 != 0 && r & 8 == 0, r & 4 != 0, r & 16 != 0, r & 32 != 0 && r & 64 == 0, r & 128 != 0] });
    }
    v
}

macro_rules! typed {
    ($m:ident, $n:expr) => {
        rows($n).into_iter().map(|f| Fact { stage: stage!($m, f.stage), from: f.from, to: f.to, app: f.app, b: f.b })
            .collect::<Vec<_>>()
    };
}

#[derive(Clone, Copy)]
enum Mode { Time(usize), Mem(bool) }

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); v[v.len() / 2] }

fn run_cell(mode: Mode, name: &str, hand: &dyn Fn() -> u64, pruv: &dyn Fn() -> u64) {
    assert_eq!(hand(), pruv(), "{name}");
    match mode {
        Mode::Time(rounds) => {
            let time = |f: &dyn Fn() -> u64| { let t = Instant::now(); black_box(f()); t.elapsed().as_nanos() as f64 };
            let (mut h, mut p, mut r) = (Vec::new(), Vec::new(), Vec::new());
            for round in 0..rounds {
                let (a, b) = if round % 2 == 0 {
                    let a = time(hand);
                    (a, time(pruv))
                } else {
                    let b = time(pruv);
                    (time(hand), b)
                };
                h.push(a);
                p.push(b);
                r.push(b / a);
            }
            let lo = r.iter().cloned().fold(f64::INFINITY, f64::min);
            let hi = r.iter().cloned().fold(0.0, f64::max);
            println!("{name}: hand {:.0} ns, Pruv {:.0} ns, ratio {:.3} ({lo:.3}-{hi:.3})", median(h), median(p), median(r));
        }
        Mode::Mem(use_pruv) => {
            let f = if use_pruv { pruv } else { hand };
            let live = LIVE.load(Ordering::Relaxed);
            ALLOCS.store(0, Ordering::Relaxed);
            PEAK.store(live, Ordering::Relaxed);
            black_box(f());
            println!("{} {}", ALLOCS.load(Ordering::Relaxed), PEAK.load(Ordering::Relaxed) - live);
        }
    }
}

fn perf(mode: Mode, only: &str) {
    for (name, n) in [("decide M", 10_000), ("decide L", 1_000_000)] {
        if only.is_empty() || only == name {
            let (h, p) = (typed!(hand, n), typed!(sol, n));
            run_cell(mode, name,
                &|| black_box(&h).iter().map(|f| code!(hand, decide!(hand, f))).sum(),
                &|| black_box(&p).iter().map(|f| code!(sol, decide!(sol, f))).sum());
        }
    }
    // one active-stage call with app == to, repeated 1,000,000 times
    if only.is_empty() || only == "decide tiny" {
        let (from, to) = ("2026.12.04-a1b2c".to_string(), "2026.12.04-a1b2d".to_string());
        let b = [false, false, true, false, false, false];
        run_cell(mode, "decide tiny",
            &|| (0..1_000_000).map(|_| code!(hand, hand::decide(black_box(Some(hand::Stage::WaitingExit)),
                black_box(&from), black_box(&to), black_box(&to), facts!(hand, black_box(b))))).sum(),
            &|| (0..1_000_000).map(|_| code!(sol, sol::decide(black_box(Some(sol::Stage::WaitingExit)),
                black_box(&from), black_box(&to), black_box(&to), facts!(sol, black_box(b))))).sum());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(Mode::Time(args[2].parse().unwrap()), ""),
        "mem" => perf(Mode::Mem(args[3] == "pruv"), &args[2]),
        _ => panic!("usage: cases <file> | perf <rounds> | mem <cell> <hand|pruv>"),
    }
}
