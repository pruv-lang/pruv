#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn count(&mut self) -> usize { self.word().parse().unwrap() }
    fn bit(&mut self) -> bool { self.word() == "1" }
    fn offset(&mut self) -> Option<u64> {
        let w = self.word();
        if w == "x" { None } else { Some(w.parse().unwrap()) }
    }
    fn text(&mut self) -> String {
        let w = self.word();
        if w == "-" { return String::new(); }
        let bytes = (0..w.len()).step_by(2).map(|i| u8::from_str_radix(&w[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn keys(&mut self) -> Vec<String> { (0..self.count()).map(|_| self.text()).collect() }
}

/// One effect as the host sees it; each lane gets its own record type.
#[derive(Clone)]
struct Row { at: i64, action: String, label: String, result: u8 }

macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::$m as m;
            pub fn effects(rows: &[super::Row]) -> Vec<m::Effect> {
                rows.iter().map(|r| m::Effect {
                    at: r.at,
                    action: r.action.clone(),
                    label: r.label.clone(),
                    result: match r.result { 0 => m::Outcome::Done, 1 => m::Outcome::Failed, _ => m::Outcome::Unknown },
                }).collect()
            }
            pub fn page(p: &m::Page) -> String {
                format!("{} {}", p.from, p.next.map_or("x".to_string(), |n| n.to_string()))
            }
            pub fn indexes(v: &[usize]) -> String {
                v.iter().map(usize::to_string).collect::<Vec<_>>().join(" ")
            }
            pub fn shown(v: &[m::Shown]) -> String {
                v.iter().map(|s| {
                    let source = match s.source { m::Source::Run => 'r', m::Source::Effect => 'e' };
                    let fold = match s.fold {
                        m::Fold::Alone => "a".to_string(),
                        m::Fold::Lead(n) => format!("l{n}"),
                        m::Fold::Member => "m".to_string(),
                    };
                    format!("{source}{}{fold}", s.index)
                }).collect::<Vec<_>>().join(" ")
            }
            pub fn stream(more: bool, failed: bool) -> m::Stream { m::Stream { more, failed } }
        }
    };
}
lane!(h, hand);
lane!(p, pruv);

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut input = Input(line.split_whitespace());
        let op = input.word();
        let (a, b) = match op {
            "first" => {
                let (old, new) = (input.keys(), input.keys());
                let (old_next, new_next) = (input.offset(), input.offset());
                (h::page(&hand::merge_first(&old, &new, old_next, new_next)),
                 p::page(&pruv::merge_first(&old, &new, old_next, new_next)))
            }
            "more" => {
                let (old, new) = (input.keys(), input.keys());
                (h::indexes(&hand::merge_more(&old, &new)), p::indexes(&pruv::merge_more(&old, &new)))
            }
            "visible" => {
                let only = input.bit();
                let (rm, rf) = (input.bit(), input.bit());
                let runs: Vec<i64> = (0..input.count()).map(|_| input.int()).collect();
                let (em, ef) = (input.bit(), input.bit());
                let rows: Vec<Row> = (0..input.count()).map(|_| Row {
                    at: input.int(), action: input.text(), label: input.text(), result: input.count() as u8,
                }).collect();
                (h::shown(&hand::visible_rows(only, &runs, h::stream(rm, rf), &h::effects(&rows), h::stream(em, ef))),
                 p::shown(&pruv::visible_rows(only, &runs, p::stream(rm, rf), &p::effects(&rows), p::stream(em, ef))))
            }
            other => panic!("unknown operation {other}"),
        };
        assert!(input.0.next().is_none());
        println!("{a}|{b}");
    }
}

fn sample<T>(calls: usize, f: &dyn Fn() -> T) -> u128 {
    let start = Instant::now();
    for _ in 0..calls {
        black_box(f());
    }
    start.elapsed().as_nanos()
}

/// Allocations of one call and the peak heap it adds.
fn heap<T>(f: &dyn Fn() -> T) -> (usize, usize) {
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let live0 = LIVE.load(Ordering::Relaxed);
    PEAK.store(live0, Ordering::Relaxed);
    black_box(f());
    (ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live0)
}

fn measure<H, P>(cell: &str, n: usize, rounds: usize, calls: usize, h: &dyn Fn() -> H, p: &dyn Fn() -> P) {
    let mut hand = Vec::new();
    let mut pruv = Vec::new();
    sample(calls, h);
    sample(calls, p);
    for round in 0..rounds {
        if round % 2 == 0 {
            hand.push(sample(calls, h));
            pruv.push(sample(calls, p));
        } else {
            pruv.push(sample(calls, p));
            hand.push(sample(calls, h));
        }
    }
    hand.sort_unstable();
    pruv.sort_unstable();
    let hand_ns = hand[rounds / 2].max(1) as f64;
    let pruv_ns = pruv[rounds / 2].max(1) as f64;
    let (ha, hp) = heap(h);
    let (pa, pp) = heap(p);
    println!("{cell} {n}: hand {:.1} ns/call, Pruv {:.1} ns/call, {:.3}x; allocs {ha} / {pa}; peak heap {hp} / {pp}",
        hand_ns / calls as f64, pruv_ns / calls as f64, pruv_ns / hand_ns);
}

fn keys(range: std::ops::Range<usize>) -> Vec<String> { range.map(|i| format!("run-{i}")).collect() }

/// `perf <cell> <n> <rounds> <calls>` times both lanes; `mem <lane> <cell> <n> <calls>` runs one lane for max RSS.
fn run(only: Option<&str>, cell: &str, n: usize, rounds: usize, calls: usize) {
    macro_rules! go {
        ($h:expr, $p:expr) => {{
            let (h, p) = ($h, $p);
            match only {
                Some("hand") => { sample(calls, &h); }
                Some("pruv") => { sample(calls, &p); }
                _ => measure(cell, n, rounds, calls, &h, &p),
            }
        }};
    }
    if cell == "merge_first" {
        let (old, new) = (keys(0..n), keys(n / 2..n + n / 2));
        assert_eq!(h::page(&hand::merge_first(&old, &new, Some(200), Some(100))),
                   p::page(&pruv::merge_first(&old, &new, Some(200), Some(100))));
        go!(|| hand::merge_first(black_box(&old), &new, Some(200), Some(100)),
            || pruv::merge_first(black_box(&old), &new, Some(200), Some(100)));
        return;
    }
    // `visible_rows`: all rows, mixed effects. `group`: effects only, long runs of equal effects.
    let group = cell == "group";
    let runs: Vec<i64> = if group { Vec::new() } else { (0..n).map(|i| ((n - i) * 2) as i64).collect() };
    let rows: Vec<Row> = (0..n).map(|i| Row {
        at: ((n - i) * 2 / 3 * 3) as i64,
        action: if group { "task-click" } else if i % 3 == 0 { "local-command" } else { "task-click" }.to_string(),
        label: if group { format!("Save {}", i / 40) } else { "Save".to_string() },
        result: if !group && i % 5 == 0 { 2 } else { 0 },
    }).collect();
    let (he, pe) = (h::effects(&rows), p::effects(&rows));
    let (hs, ps) = (h::stream(true, false), p::stream(true, false));
    assert_eq!(h::shown(&hand::visible_rows(group, &runs, hs, &he, hs)),
               p::shown(&pruv::visible_rows(group, &runs, ps, &pe, ps)));
    go!(|| hand::visible_rows(group, black_box(&runs), hs, &he, hs),
        || pruv::visible_rows(group, black_box(&runs), ps, &pe, ps));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let int = |i: usize| args[i].parse::<usize>().unwrap();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => run(None, &args[2], int(3), int(4), int(5)),
        "mem" => run(Some(&args[2]), &args[3], int(4), 1, int(5)),
        other => panic!("unknown mode {other}"),
    }
}
