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
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let now = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(now, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

// The packet format lives only here: the harness builds each side's own types and prints both answers in one form.
struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn word(&mut self) -> &str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn size(&mut self) -> usize { self.word().parse().unwrap() }
    fn bit(&mut self) -> bool { self.int() == 1 }
    fn strings(&mut self) -> Vec<String> { (0..self.size()).map(|_| self.string()).collect() }
    fn string(&mut self) -> String {
        let word = self.word();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    text.bytes().map(|b| format!("{b:02x}")).collect()
}

fn show(values: &[usize]) -> String {
    values.iter().map(usize::to_string).collect::<Vec<_>>().join(" ")
}

struct RawLine { kind: u8, ok: bool, id: String, url: String, title: String, at: i64, who: u8 }

macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::{$m, hex, show, RawLine};

            pub fn who(code: u8) -> $m::Who {
                if code == 1 { $m::Who::User } else { $m::Who::Agent }
            }

            pub fn lines(raw: &[RawLine]) -> Vec<$m::Line> {
                raw.iter().map(|r| $m::Line {
                    kind: match r.kind {
                        0 => $m::LineKind::Bad,
                        1 => $m::LineKind::Meta,
                        2 => $m::LineKind::Visit,
                        3 => $m::LineKind::Title,
                        _ => $m::LineKind::Other,
                    },
                    ok: r.ok, id: r.id.clone(), url: r.url.clone(), title: r.title.clone(), at: r.at, who: who(r.who),
                }).collect()
            }

            pub fn replay(lines: &Vec<$m::Line>, cutoff: i64, newline: bool) -> String {
                let r = $m::replay(lines, cutoff, newline);
                let mut answer = format!("{} {} {}", u8::from(r.header), r.file_lines, u8::from(r.need_rewrite));
                for fate in r.fates.iter() {
                    match fate {
                        $m::Fate::Kept(at) => answer.push_str(&format!(" K{at}")),
                        $m::Fate::Damaged => answer.push_str(" D"),
                        $m::Fate::Header => answer.push_str(" H"),
                        $m::Fate::Skipped => answer.push_str(" S"),
                        $m::Fate::Stopped => answer.push_str(" X"),
                    }
                }
                answer.push_str(" ;");
                for row in r.rows.iter() {
                    answer.push_str(&format!(" {}:{}:{}", row.line, hex(&row.url), hex(&row.title)));
                }
                answer
            }

            pub fn keep(items: &[(usize, bool)]) -> String {
                let rows: Vec<_> = items.iter().map(|&(units, dropped)| $m::RowSize { units, dropped }).collect();
                let kept = $m::keep_rows(&rows);
                let mut all = vec![kept.total];
                all.extend(kept.rows.iter());
                show(&all)
            }

            pub fn visits(items: &[(String, u8, i64)]) -> Vec<$m::Visit> {
                items.iter().map(|(id, w, at)| $m::Visit { id: id.clone(), who: who(*w), at: *at }).collect()
            }

            pub fn range(items: &[(String, u8, i64)], w: u8, range: u8, now: i64) -> String {
                let wanted = if w == 0 { None } else { Some(who(w)) };
                let range = match range {
                    0 => $m::Range::Hour,
                    1 => $m::Range::Day,
                    2 => $m::Range::Week,
                    3 => $m::Range::Month,
                    _ => $m::Range::All,
                };
                show(&$m::remove_by_range(&visits(items), wanted, range, now))
            }

            pub fn outcome(broken: bool, selected: usize, rewrite: bool, buffered: bool) -> String {
                match $m::remove_outcome(broken, selected, rewrite, buffered) {
                    $m::Removal::BrokenNone => "broken-none",
                    $m::Removal::BrokenDrop => "broken-drop",
                    $m::Removal::Done => "done",
                    $m::Removal::Flush => "flush",
                    $m::Removal::Rewrite => "rewrite",
                }.to_string()
            }
        }
    };
}

lane!(h_lane, hand);
lane!(p_lane, pruv);

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut input = Input(line.split_whitespace());
        let (h, p) = match input.word() {
            "units" => {
                let (url, title) = (input.string(), input.string());
                (hand::row_units(&url, &title).to_string(), pruv::row_units(&url, &title).to_string())
            }
            "clip" => {
                let title = input.string();
                (hex(&hand::clip_title(&title)), hex(&pruv::clip_title(&title)))
            }
            "keep" => {
                let n = input.size();
                let items: Vec<_> = (0..n).map(|_| (input.size(), input.bit())).collect();
                (h_lane::keep(&items), p_lane::keep(&items))
            }
            "expire" => {
                let (cutoff, n) = (input.int(), input.size());
                let ats: Vec<_> = (0..n).map(|_| input.int()).collect();
                (hand::expire_count(&ats, cutoff).to_string(), pruv::expire_count(&ats, cutoff).to_string())
            }
            "limit" => {
                let n = input.size();
                let units: Vec<_> = (0..n).map(|_| input.size()).collect();
                (hand::limit_drop(&units).to_string(), pruv::limit_drop(&units).to_string())
            }
            "replay" => {
                let (cutoff, newline, n) = (input.int(), input.bit(), input.size());
                let raw: Vec<_> = (0..n).map(|_| RawLine {
                    kind: input.int() as u8, ok: input.bit(), id: input.string(), url: input.string(),
                    title: input.string(), at: input.int(), who: input.int() as u8,
                }).collect();
                (h_lane::replay(&h_lane::lines(&raw), cutoff, newline), p_lane::replay(&p_lane::lines(&raw), cutoff, newline))
            }
            "ids" => {
                let n = input.size();
                let items: Vec<_> = (0..n).map(|_| (input.string(), 1u8, 0i64)).collect();
                let wanted = input.strings();
                (show(&hand::remove_by_ids(&h_lane::visits(&items), &wanted)),
                 show(&pruv::remove_by_ids(&p_lane::visits(&items), &wanted)))
            }
            "range" => {
                let (who, range, now, n) = (input.int() as u8, input.int() as u8, input.int(), input.size());
                let items: Vec<_> = (0..n).map(|_| {
                    let at = input.int();
                    (String::new(), input.int() as u8, at)
                }).collect();
                (h_lane::range(&items, who, range, now), p_lane::range(&items, who, range, now))
            }
            "outcome" => {
                let (broken, selected, rewrite, buffered) = (input.bit(), input.size(), input.bit(), input.bit());
                (h_lane::outcome(broken, selected, rewrite, buffered), p_lane::outcome(broken, selected, rewrite, buffered))
            }
            other => panic!("unknown operation {other}"),
        };
        assert!(input.0.next().is_none());
        println!("{h}|{p}");
    }
}

// Allocation count and peak heap above the starting level of one call.
#[cfg(not(hand_only))]
fn memory<T>(f: &impl Fn() -> T) -> (u64, u64) {
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let before = ALLOCS.load(Ordering::Relaxed);
    let result = f();
    let counts = (ALLOCS.load(Ordering::Relaxed) - before, PEAK.load(Ordering::Relaxed) - base);
    black_box(result);
    counts
}

#[cfg(not(hand_only))]
fn measure<H, P>(name: &str, rounds: usize, calls: usize, hand: impl Fn() -> H, pruv: impl Fn() -> P) {
    fn sample<T>(calls: usize, f: &impl Fn() -> T) -> f64 {
        let start = Instant::now();
        for _ in 0..calls { black_box(f()); }
        start.elapsed().as_secs_f64() * 1e9 / calls as f64
    }
    let (mut hs, mut ps) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        let (h, p) = if round % 2 == 0 {
            let h = sample(calls, &hand);
            (h, sample(calls, &pruv))
        } else {
            let p = sample(calls, &pruv);
            (sample(calls, &hand), p)
        };
        hs.push(h);
        ps.push(p);
    }
    hs.sort_by(f64::total_cmp);
    ps.sort_by(f64::total_cmp);
    let (h, p) = (hs[rounds / 2], ps[rounds / 2]);
    let (hm, pm) = (memory(&hand), memory(&pruv));
    println!("smoke {name} hand {h:.1} ns Pruv {p:.1} ns {:.3}x allocs {}/{} peak heap {}/{} (Pruv/hand)",
             p / h, pm.0, hm.0, pm.1, hm.1);
}

#[cfg(not(hand_only))]
fn perf(rounds: usize, calls: usize) {
    for (name, n) in [("replay M", 1000), ("replay L", 10000)] {
        let raw: Vec<_> = (0..n).map(|i| RawLine {
            kind: if i == 0 { 1 } else { 2 }, ok: true, id: format!("id-{i}"),
            url: format!("https://example.test/page/{i}?q=1&token=abc"), title: format!("Example page {i}"),
            at: 10, who: 1,
        }).collect();
        let (h, p) = (h_lane::lines(&raw), p_lane::lines(&raw));
        assert_eq!(h_lane::replay(&h, 0, true), p_lane::replay(&p, 0, true));
        measure(name, rounds, calls, || hand::replay(black_box(&h), 0, true),
                                     || pruv::replay(black_box(&p), 0, true));
    }
    let units = vec![1024usize; 10_000];
    assert_eq!(hand::limit_drop(&units), pruv::limit_drop(&units));
    measure("limit_drop L", rounds, calls * 100, || hand::limit_drop(black_box(&units)),
                                               || pruv::limit_drop(black_box(&units)));
    let url = "https://example.test/".repeat(35);
    let title = "길이😀".repeat(45);
    assert_eq!(hand::row_units(&url, &title), pruv::row_units(&url, &title));
    measure("row_units M", rounds, calls * 1000, || hand::row_units(black_box(&url), black_box(&title)),
                                               || pruv::row_units(black_box(&url), black_box(&title)));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        other => panic!("unknown mode {other}"),
    }
}
