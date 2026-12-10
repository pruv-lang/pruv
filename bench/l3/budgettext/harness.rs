#![allow(dead_code, unused_imports)]
// LMAP-ACS harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes in
// alternation; `mem <n> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads the max RSS of
// that process). Case lines are packets that live only here; each lane gets its own enums and records. Text is hex.
// refusalWire: the hand returns one WireText, Pruv gives refusal_wire_args + refusal_wire_key (LMAPUS-L1 /
// LMAPPLAN107-G1); this file joins the two into the same row.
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
fn grow(n: usize) { let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64; PEAK.fetch_max(now, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); grow(n); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn hx(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn b(x: bool) -> u8 { x as u8 }
// An owned Pruv text result: String on rs/rust, PruvText on rs/llvm (run.py adds that impl). Perf reads tlen in
// place, so the copy in text() is not timed.
trait Out { fn text(self) -> String; fn tlen(&self) -> usize; }
impl Out for String { fn text(self) -> String { self } fn tlen(&self) -> usize { self.len() } }
@OUTIMPL@

fn hand_counter(i: usize) -> hand::BudgetCounter {
    use hand::BudgetCounter::*;
    [Time, Delegations, Commands, Reviews, Checks][i]
}
fn sol_counter(i: usize) -> sol::BudgetCounter {
    match i {
        0 => sol::BudgetCounter::Time,
        1 => sol::BudgetCounter::Delegations,
        2 => sol::BudgetCounter::Commands,
        3 => sol::BudgetCounter::Reviews,
        4 => sol::BudgetCounter::Checks,
        _ => panic!("bad counter {i}"),
    }
}
fn hand_lang(i: usize) -> hand::Lang { if i == 1 { hand::Lang::En } else { hand::Lang::Ko } }
fn sol_lang(i: usize) -> sol::Lang { if i == 1 { sol::Lang::En } else { sol::Lang::Ko } }
// u: activeMs then the 4 counts; l: timeMinutes then the 4 counts
fn hand_limits(l: &[usize]) -> hand::BudgetLimits {
    hand::BudgetLimits { time_minutes: l[0], delegations: l[1], commands: l[2], reviews: l[3], checks: l[4] }
}
fn sol_limits(l: &[usize]) -> sol::BudgetLimits {
    sol::BudgetLimits { time_minutes: l[0], delegations: l[1], commands: l[2], reviews: l[3], checks: l[4] }
}
fn hand_budget(u: &[usize], l: &[usize], unlimited: bool) -> hand::RequestBudget {
    let used = hand::BudgetUsage { active_ms: u[0], delegations: u[1], commands: u[2], reviews: u[3], checks: u[4] };
    hand::RequestBudget { used, limits: hand_limits(l), unlimited }
}
fn sol_budget(u: &[usize], l: &[usize], unlimited: bool) -> sol::RequestBudget {
    let used = sol::BudgetUsage { active_ms: u[0], delegations: u[1], commands: u[2], reviews: u[3], checks: u[4] };
    sol::RequestBudget { used, limits: sol_limits(l), unlimited }
}

// R counter ms u0..u3 l0..l4 unlimited lang   refusal, continueText, refusalWire
// L unlimited limit lang                     limitText
// C lang                                     cardMissing
// B has l0..l4                               budgetUnitOf
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let n = |k: usize| -> usize { w[k].parse().unwrap() };
    match w[0] {
        "R" => {
            let c = n(1);
            let u: Vec<usize> = (2..7).map(n).collect();
            let l: Vec<usize> = (7..12).map(n).collect();
            let (unl, lang) = (n(12) == 1, n(13));
            let hb = hand_budget(&u, &l, unl);
            let hw = hand::refusal_wire(hand_counter(c), &hb);
            let h = format!("{} {} {} {} {}", hx(&hand::budget_refusal(hand_counter(c), &hb, hand_lang(lang))),
                hx(&hand::budget_continue_text(hand_counter(c), &hb, hand_lang(lang))), hx(&hw.key), hw.used, hw.limit);
            let pa = sol::refusal_wire_args(sol_counter(c), sol_budget(&u, &l, unl));
            let key = sol::refusal_wire_key(sol_counter(c)).text();
            let p = format!("{} {} {} {} {}",
                hx(&sol::budget_refusal(sol_counter(c), sol_budget(&u, &l, unl), sol_lang(lang)).text()),
                hx(&sol::budget_continue_text(sol_counter(c), sol_budget(&u, &l, unl), sol_lang(lang)).text()),
                hx(&key), pa.used, pa.limit);
            format!("{h}\t{p}")
        }
        "L" => {
            let (unl, limit, lang) = (n(1) == 1, n(2), n(3));
            format!("{}\t{}", hx(&hand::limit_text(unl, limit, hand_lang(lang))),
                hx(&sol::limit_text(unl, limit, sol_lang(lang)).text()))
        }
        "C" => format!("{}\t{}", hx(&hand::budget_card_missing(hand_lang(n(1)))),
            hx(&sol::budget_card_missing(sol_lang(n(1))).text())),
        "B" => {
            let has = n(1) == 1;
            let l: Vec<usize> = (2..7).map(n).collect();
            let h = hand::budget_unit_of(if has { Some(hand_limits(&l)) } else { None });
            let p = sol::budget_unit_of(if has { Some(sol_limits(&l)) } else { None });
            format!("{} {} {} {} {} {}\t{} {} {} {} {} {}", h.limits.time_minutes, h.limits.delegations, h.limits.commands,
                h.limits.reviews, h.limits.checks, b(h.default_unlimited), p.limits.time_minutes, p.limits.delegations,
                p.limits.commands, p.limits.reviews, p.limits.checks, b(p.default_unlimited))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// n calls over all counters, limited and unlimited, both languages; built once, outside the timed loop
struct In { c: usize, u: [usize; 5], unl: bool, lang: usize }

fn inputs(n: usize) -> Vec<In> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|i| {
        let r = xs(&mut s);
        let u = [(r % 30_000_000) as usize, ((r >> 8) % 30) as usize, ((r >> 16) % 5) as usize, ((r >> 24) % 4) as usize,
                 ((r >> 32) % 3) as usize];
        let unl = (i / 5) % 2 == 1;
        In { c: i % 5, u, unl, lang: (i / 10) % 2 }
    }).collect()
}
const LIMITS: [usize; 5] = [120, 24, 3, 2, 1];

type Lane<'a> = (&'static str, Box<dyn Fn() -> u64 + 'a>);

fn lanes<'a>(h: &'a [(hand::BudgetCounter, hand::RequestBudget, hand::Lang)],
             p: &'a [(sol::BudgetCounter, sol::RequestBudget, sol::Lang)]) -> Vec<Lane<'a>> {
    vec![
        ("refusal_hand", Box::new(move || h.iter().map(|x| hand::budget_refusal(x.0, black_box(&x.1), x.2).len() as u64).sum())),
        ("refusal_pruv", Box::new(move || p.iter().map(|x| sol::budget_refusal(x.0, black_box(x.1), x.2).tlen() as u64).sum())),
        ("continue_hand", Box::new(move || h.iter().map(|x| hand::budget_continue_text(x.0, black_box(&x.1), x.2).len() as u64).sum())),
        ("continue_pruv", Box::new(move || p.iter().map(|x| sol::budget_continue_text(x.0, black_box(x.1), x.2).tlen() as u64).sum())),
    ]
}

fn data(n: usize) -> (Vec<(hand::BudgetCounter, hand::RequestBudget, hand::Lang)>,
                      Vec<(sol::BudgetCounter, sol::RequestBudget, sol::Lang)>) {
    let xs = inputs(n);
    (xs.iter().map(|x| (hand_counter(x.c), hand_budget(&x.u, &LIMITS, x.unl), hand_lang(x.lang))).collect(),
     xs.iter().map(|x| (sol_counter(x.c), sol_budget(&x.u, &LIMITS, x.unl), sol_lang(x.lang))).collect())
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let (h, p) = data(n);
    let lanes = lanes(&h, &p);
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
            let (name, m, al, s) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{s}}}");
        }
    }
}

fn mem(n: usize, lane: &str) {
    let (h, p) = data(n);
    let lanes = lanes(&h, &p);
    let run = &lanes.iter().find(|l| l.0 == lane).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
