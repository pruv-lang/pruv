// `cases <file>` prints `hand|pruv` per case line; `perf <rounds>` times both lanes; `mem <cell> <hand|pruv>` prints the
// allocations and peak heap of one call. The runner fills @SOL@ and @HAND@. Packets live only here.
#![allow(dead_code, unused_macros, unused_imports)]
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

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
static COUNTING: Counting = Counting;

fn bit(b: bool) -> &'static str {
    if b { "1" } else { "0" }
}

fn unhex(h: &str) -> String {
    let bytes = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! kind {
    ($m:ident, $word:expr) => {
        match $word {
            "0" => $m::ParseKind::SqlNull,
            "1" => $m::ParseKind::ParseFailure,
            "2" => $m::ParseKind::Object,
            "3" => $m::ParseKind::Array,
            "4" => $m::ParseKind::JsonNull,
            "5" => $m::ParseKind::Scalar,
            other => panic!("Unknown parse kind {other}"),
        }
    };
}

macro_rules! text {
    ($m:ident, $word:expr) => {
        match $word {
            "0" => $m::Text::NonEmpty,
            "1" => $m::Text::Empty,
            "2" => $m::Text::NotText,
            other => panic!("Unknown text kind {other}"),
        }
    };
}

macro_rules! lane {
    ($m:ident, $input:expr) => {{
        let mut words = $input.split(' ');
        let op = words.next().unwrap();
        let w: Vec<&str> = words.collect();
        let n = |i: usize| w[i].parse::<i64>().unwrap();
        match op {
            "D" => bit($m::detail_kept(kind!($m, w[0]))).to_string(),
            "U" => bit($m::undo_present(kind!($m, w[0]))).to_string(),
            "R" => {
                let counts = $m::Counts { imported: n(1), already: n(2), needs_action: n(3), failed: n(4),
                    planned: n(5), undone: n(6), undoable: n(7) };
                let row = $m::run_fields(n(0), counts, w[8] == "1");
                let c = row.counts;
                [row.folders, c.imported, c.already, c.needs_action, c.failed, c.planned, c.undone, c.undoable,
                    i64::from(row.has_ended)].map(|v| v.to_string()).join(" ")
            }
            "I" => {
                let f = $m::item_fields(w[0] == "1", w[1] == "1", w[2] == "1", kind!($m, w[3]));
                [f.target, f.outcome, f.code, f.undo].map(bit).join(" ")
            }
            "C" => $m::chunk_plan(w[0].parse().unwrap()).iter()
                .map(|c| format!("{} {}", c.from, c.end)).collect::<Vec<_>>().join(" "),
            "O" => {
                let source = if w[0] == "0" { None } else {
                    Some($m::Source { tool: text!($m, w[1]), app: text!($m, w[2]), display: text!($m, w[3]) })
                };
                let o = $m::origin_fields(source);
                [o.tool, o.app, o.display].map(bit).join(" ")
            }
            "L" => {
                let ids: Vec<String> = w.iter().map(|r| unhex(&r[1..])).collect();
                $m::latest_per_ref(&ids).iter().map(|i| i.to_string()).collect::<Vec<_>>().join(" ")
            }
            _ => panic!("Unknown operation {op}"),
        }
    }};
}

// ---------------------------------------------------------------- perf (smoke)
#[cfg(pruv)]
fn time<T>(reps: usize, mut f: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    for _ in 0..reps {
        drop(black_box(f()));
    }
    start.elapsed().as_nanos() as f64 / reps as f64
}

#[cfg(pruv)]
fn heap<T>(mut f: impl FnMut() -> T) -> (u64, u64) {
    let live = LIVE.load(Ordering::Relaxed);
    ALLOCS.store(0, Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    let out = black_box(f());
    let counts = (ALLOCS.load(Ordering::Relaxed), PEAK.load(Ordering::Relaxed) - live);
    drop(out);
    counts
}

#[cfg(pruv)]
fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

#[cfg(pruv)]
macro_rules! cell {
    ($mode:expr, $name:expr, $reps:expr, $hand:expr, $pruv:expr) => {{
        match $mode {
            Mode::Time(rounds) => {
                let (mut h, mut p, mut r) = (Vec::new(), Vec::new(), Vec::new());
                for round in 0..rounds {
                    let (a, b) = if round % 2 == 0 {
                        let a = time($reps, || $hand);
                        (a, time($reps, || $pruv))
                    } else {
                        let b = time($reps, || $pruv);
                        (time($reps, || $hand), b)
                    };
                    h.push(a);
                    p.push(b);
                    r.push(b / a);
                }
                let lo = r.iter().cloned().fold(f64::INFINITY, f64::min);
                let hi = r.iter().cloned().fold(0.0, f64::max);
                println!("{}: hand {:.1} ns, Pruv {:.1} ns, ratio {:.3} ({:.3}-{:.3})",
                    $name, median(h), median(p), median(r), lo, hi);
            }
            Mode::Mem(pruv) => {
                let (allocs, peak) = if pruv { heap(|| $pruv) } else { heap(|| $hand) };
                println!("{allocs} {peak}");
            }
        }
    }};
}

#[cfg(pruv)]
#[derive(Clone, Copy)]
enum Mode {
    Time(usize),
    Mem(bool),
}

#[cfg(pruv)]
fn perf(mode: Mode, only: &str) {
    for (name, size, reps) in [("latest M", 16_000, 40), ("latest L", 256_000, 4)] {
        if only.is_empty() || only == name {
            let ids: Vec<String> = (0..size).map(|i| format!("ref-{}", i % (size / 2))).collect();
            assert!(hand::latest_per_ref(&ids)[..] == sol::latest_per_ref(&ids)[..]);
            cell!(mode, name, reps, hand::latest_per_ref(black_box(&ids)), sol::latest_per_ref(black_box(&ids)));
        }
    }
    if only.is_empty() || only == "chunk M" {
        cell!(mode, "chunk M", 1000, hand::chunk_plan(black_box(256_001)), sol::chunk_plan(black_box(256_001)));
    }
    if only.is_empty() || only == "item tiny" {
        cell!(mode, "item tiny", 1_000_000,
            hand::item_fields(black_box(true), black_box(false), black_box(true), black_box(hand::ParseKind::JsonNull)),
            sol::item_fields(black_box(true), black_box(false), black_box(true), black_box(sol::ParseKind::JsonNull)));
    }
    if only.is_empty() || only == "origin tiny" {
        cell!(mode, "origin tiny", 1_000_000,
            hand::origin_fields(black_box(Some(hand::Source { tool: hand::Text::NonEmpty, app: hand::Text::Empty,
                display: hand::Text::NotText }))),
            sol::origin_fields(black_box(Some(sol::Source { tool: sol::Text::NonEmpty, app: sol::Text::Empty,
                display: sol::Text::NotText }))));
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for input in std::fs::read_to_string(&args[2]).unwrap().lines() {
                let hand = lane!(hand, input);
                #[cfg(pruv)]
                println!("{}|{}", hand, lane!(sol, input));
                #[cfg(not(pruv))]
                println!("{hand}");
            }
        }
        #[cfg(pruv)]
        "perf" => perf(Mode::Time(args[2].parse().unwrap()), ""),
        #[cfg(pruv)]
        "mem" => perf(Mode::Mem(args[3] == "pruv"), &args[2]),
        _ => panic!("Unknown mode"),
    }
}
