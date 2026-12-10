#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-ABT harness: `cases` reads case lines on stdin and prints `<hand>|<pruv>` per line; `perf <rounds> <cell> <n>`
// times both lanes (alternating); `rss <cell> <n> hand|pruv` runs one lane once (run.py reads its max RSS). The compiled
// Pruv module is @SOL@, the hand Rust is @HAND@. Case lines are tab-separated, kinds and actions by enum name, bools 0/1,
// an absent value `~`:
//   S a b blob_eq                                                      -> 0/1
//   I before safe state eq_before readable after eq_after shared mixed -> <pre>,<need_read 0/1>,<verdict>
//   W item(Action:Kind) probe current eq_current bytes_ok place_failed -> gate name, or the write_end name after ReadBlob
//   E state has_item current eq_current                                -> 0/1
//   T slots(`_` none; `;`-joined, `~` or moved,snapshot,concurrent,overflow,mixed) -> refusal, or Shared / Mixed / Clean
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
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

fn flag(w: &str) -> bool { w == "1" }
fn bit(b: bool) -> String { (b as u8).to_string() }

// one generated path state for the M cell: kind numbers 0..5 and the flags
#[derive(Clone, Copy)]
struct State { before: u8, state: u8, eq_before: bool, readable: bool, has_after: bool, after: u8, eq_after: bool, shared: bool, mixed: bool }

macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::{bit, flag, State};
            use super::$m as m;

            fn kind(w: &str) -> m::Kind {
                match w {
                    "Absent" => m::Kind::Absent, "File" => m::Kind::File, "Skipped" => m::Kind::Skipped,
                    "Exec" => m::Kind::Exec, "Link" => m::Kind::Link, _ => panic!("kind {w}") }
            }
            fn opt_kind(w: &str) -> Option<m::Kind> { if w == "~" { None } else { Some(kind(w)) } }
            fn kind_of(n: u8) -> m::Kind {
                match n { 0 => m::Kind::Absent, 1 => m::Kind::File, 2 => m::Kind::Skipped, 3 => m::Kind::Exec, _ => m::Kind::Link }
            }
            fn action(w: &str) -> m::Action {
                match w { "Trash" => m::Action::Trash, "Write" => m::Action::Write, _ => panic!("action {w}") }
            }
            fn item(w: &str) -> Option<m::Item> {
                if w == "~" { return None; }
                let (a, k) = w.split_once(':').unwrap();
                Some(m::Item { action: action(a), before: kind(k) })
            }
            fn slot(w: &str) -> Option<m::Slot> {
                if w == "~" { return None; }
                let f: Vec<bool> = w.split(',').map(flag).collect();
                Some(m::Slot { moved: f[0], has_snapshot: f[1], has_concurrent: f[2], overflow: f[3], mixed: f[4] })
            }
            fn verdict_name(v: m::Verdict) -> String {
                match v {
                    m::Verdict::Nothing => "Nothing".into(), m::Verdict::Missing => "Missing".into(),
                    m::Verdict::ReadFailed => "ReadFailed".into(), m::Verdict::Trash => "Trash".into(),
                    m::Verdict::Restore => "Restore".into(),
                    m::Verdict::Protect(a, r) => format!("Protect({a:?} {r:?})"),
                }
            }

            // host glue in the order the TypeScript runs its IO: pre -> (probe) -> need_read -> (read) -> verdict
            fn item_row(w: &[&str]) -> String {
                let before = opt_kind(w[1]);
                match (m::item_pre(before, flag(w[2])), before) {
                    (m::Pre::ProtectMissing, _) => "ProtectMissing,0,Missing".to_string(),
                    (m::Pre::Probe, Some(b)) => {
                        let (state, eq_before) = (kind(w[3]), flag(w[4]));
                        let need = m::need_read(b, state, eq_before);
                        let v = m::item_verdict(b, state, eq_before, flag(w[5]), opt_kind(w[6]), flag(w[7]), flag(w[8]), flag(w[9]));
                        format!("Probe,{},{}", bit(need), verdict_name(v))
                    }
                    (m::Pre::Probe, None) => "Probe without a before state".to_string(),
                }
            }

            pub fn case(w: &[&str]) -> String {
                match w[0] {
                    "S" => bit(m::same(kind(w[1]), opt_kind(w[2]), flag(w[3]))),
                    "I" => item_row(w),
                    "W" => {
                        let gate = m::write_gate(item(w[1]), kind(w[2]), kind(w[3]), flag(w[4]));
                        match gate {
                            m::Gate::ReadBlob => format!("{:?}", m::write_end(flag(w[5]), flag(w[6]))),
                            g => format!("{g:?}"),
                        }
                    }
                    "E" => bit(m::trash_expect(kind(w[1]), flag(w[2]), kind(w[3]), flag(w[4]))),
                    "T" => {
                        let (mut shared, mut mixed) = (false, false);
                        let slots = if w[1] == "_" { Vec::new() } else { w[1].split(';').collect() };
                        for s in slots {
                            match m::turn_step(slot(s), shared, mixed) {
                                m::TurnStep::Go(a, b) => { shared = a; mixed = b; }
                                refusal => return format!("{refusal:?}"),
                            }
                        }
                        // the plan shows only the winning reason (shared before mixed), so project the flags the same way
                        (if shared { "Shared" } else if mixed { "Mixed" } else { "Clean" }).to_string()
                    }
                    _ => panic!("unknown case {}", w[0]),
                }
            }

            #[inline(always)]
            fn verdict_code(v: m::Verdict) -> u64 {
                match v {
                    m::Verdict::Nothing => 1, m::Verdict::Missing => 2, m::Verdict::ReadFailed => 3, m::Verdict::Trash => 4,
                    m::Verdict::Restore => 5,
                    m::Verdict::Protect(a, r) => 6 + 4 * (a == m::Action::Write) as u64 + match r {
                        m::Reason::Shared => 0, m::Reason::Mixed => 1, m::Reason::Unknown => 2, m::Reason::Changed => 3 },
                }
            }

            #[inline(always)]
            pub fn verdict_tiny() -> u64 {
                use std::hint::black_box;
                verdict_code(m::item_verdict(black_box(m::Kind::File), black_box(m::Kind::Exec), false, true,
                    Some(m::Kind::File), true, false, false))
            }

            #[inline(always)]
            pub fn gate_tiny() -> u64 {
                use std::hint::black_box;
                let item = Some(m::Item { action: m::Action::Write, before: m::Kind::File });
                match m::write_gate(black_box(item), black_box(m::Kind::File), m::Kind::File, true) {
                    m::Gate::Changed => 1, m::Gate::Pending => 2, m::Gate::Missing => 3, m::Gate::ReadBlob => 4 }
            }

            #[inline(always)]
            pub fn step_tiny() -> u64 {
                use std::hint::black_box;
                let slot = Some(m::Slot { moved: false, has_snapshot: false, has_concurrent: true, overflow: false, mixed: false });
                match m::turn_step(black_box(slot), black_box(false), false) {
                    m::TurnStep::OtherFolder => 1, m::TurnStep::Snapshots => 2,
                    m::TurnStep::Go(a, b) => 3 + a as u64 + 2 * b as u64 }
            }

            pub struct Row { before: m::Kind, state: m::Kind, after: Option<m::Kind>, s: State }

            pub fn rows(states: &[State]) -> Vec<Row> {
                states.iter().map(|&s| Row { before: kind_of(s.before), state: kind_of(s.state),
                    after: if s.has_after { Some(kind_of(s.after)) } else { None }, s }).collect()
            }

            #[inline(never)]
            pub fn verdict_many(rows: &[Row]) -> u64 {
                rows.iter().fold(0u64, |sum, r| sum.wrapping_mul(31).wrapping_add(verdict_code(m::item_verdict(r.before,
                    r.state, r.s.eq_before, r.s.readable, r.after, r.s.eq_after, r.s.shared, r.s.mixed))))
            }
        }
    };
}
lane!(h, hand);
lane!(p, sol);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    format!("{}|{}", h::case(&w), p::case(&w))
}

// ---------------------------------------------------------------- perf (smoke)
fn states(n: usize) -> Vec<State> {
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    (0..n).map(|_| {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        let v = x as usize;
        State { before: (v % 5) as u8, state: ((v >> 3) % 5) as u8, eq_before: (v >> 6) & 1 == 1, readable: (v >> 7) & 1 == 1,
            has_after: (v >> 8) & 1 == 1, after: ((v >> 9) % 5) as u8, eq_after: (v >> 12) & 1 == 1,
            shared: (v >> 13) % 7 == 0, mixed: (v >> 14) % 9 == 0 }
    }).collect()
}

type Lane = Box<dyn Fn() -> u64>;

macro_rules! cell {
    ($name:ident, $cell:expr, $n:expr) => {{
        let n: usize = $n;
        macro_rules! calls {
            ($f:ident) => { Box::new(move || (0..n).fold(0u64, |a, _| a.wrapping_mul(31).wrapping_add($name::$f()))) as Lane };
        }
        match $cell {
            "item_verdict_tiny" => calls!(verdict_tiny),
            "write_gate_tiny" => calls!(gate_tiny),
            "turn_step_tiny" => calls!(step_tiny),
            "item_verdict_M" => {
                let rows = $name::rows(&states(n));
                Box::new(move || (0..20).fold(0u64, |a, _| a.wrapping_mul(31).wrapping_add($name::verdict_many(black_box(&rows))))) as Lane
            }
            _ => panic!("cell item_verdict_tiny|write_gate_tiny|turn_step_tiny|item_verdict_M"),
        }
    }};
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str, n: usize) {
    // hand and Pruv alternate round by round, the first one flipping each round
    let lanes: [(&str, Lane); 2] = [("hand", cell!(h, cell, n)), ("pruv", cell!(p, cell, n))];
    let mut times = [Vec::new(), Vec::new()];
    let mut allocs = [0u64, 0u64];
    let mut peak = [0u64, 0u64];
    let mut check = [0u64, 0u64];
    for k in 0..2 { check[k] = black_box((lanes[k].1)()); }
    for r in 0..rounds {
        for s in 0..2 {
            let k = (r + s) % 2;
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let l0 = LIVE.load(Ordering::Relaxed);
            PEAK.store(l0, Ordering::Relaxed);
            let t = Instant::now();
            check[k] = black_box((lanes[k].1)());
            let e = t.elapsed().as_nanos();
            allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
            peak[k] = peak[k].max(PEAK.load(Ordering::Relaxed) - l0);
            times[k].push(e);
        }
    }
    for k in 0..2 {
        let m = median(std::mem::take(&mut times[k]));
        println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{},\"peak_bytes\":{},\"check\":{}}}",
            lanes[k].0, allocs[k] / rounds as u64, peak[k], check[k]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], args[4].parse().unwrap()),
        "rss" => {
            let n: usize = args[3].parse().unwrap();
            let f: Lane = if args[4] == "hand" { cell!(h, args[2].as_str(), n) } else { cell!(p, args[2].as_str(), n) };
            black_box(f());
        }
        _ => panic!("usage: cases | perf <rounds> <cell> <n> | rss <cell> <n> hand|pruv"),
    }
}
