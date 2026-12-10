#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-DQ / LMAP-ZC / LMAP-AAA harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both
// lanes in alternation; `mem <n> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads the
// max RSS of that process). The compiled Pruv module is @SOL@, the hand Rust is @HAND@. A case line is a packet that
// lives only here: lists are `_` (empty) or comma-joined, texts `x` + UTF-8 hex; each lane decodes it into its own
// `Vec<Deleg>` / `Vec<Comp>` records.
//   T present text                      -> time_of (`MIN` for None)
//   A a b                               -> anchor_ok
//   R <28 lists>                        -> pickRecords: `<delegation indices>|<compaction indices>|<nd>,<nc>,<anchor>`
// An R line: turn_id turn_ptr_end turn_ptr shown(indices into turns) anchor(_ or a,b) queue_ids queue_end, then one list per
// record field: d_turn d_id d_origin d_status d_mode d_present d_at d_has_result d_undelivered d_correction d_apply
// d_pending, c_after c_has_after c_status c_kind c_restart c_present c_at c_covers c_has_covers. Status 1 = running,
// 2 = completed; mode 1..3 = research / generate / check; kind 1 = summary; every other code is `Other`.
// The host part of an R line runs once per lane with that lane's fns: `time_of` for each completedAt, `anchor_range`
// for the anchor and the shown ids. The pointer rows are decoded once per case and both lanes borrow them: one row per
// queue entry (`queue_end`: cumulative ends into queue_ids), one per turn (`turn_ptr_end`) and one per shown turn. The
// walk over them is pickDelegations' own.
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

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn ints(w: &str) -> Vec<i64> { items(w).iter().map(|x| x.parse().unwrap()).collect() }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }
fn join(v: &[usize]) -> String { v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") }

struct R {
    turn_id: Vec<String>, shown: Vec<i64>, anchor: Vec<String>,
    queue_delivery: Vec<Vec<String>>, shown_ptrs: Vec<Vec<String>>, turn_ptrs: Vec<Vec<String>>,
    d_turn: Vec<String>, d_id: Vec<String>, d_origin: Vec<i64>, d_status: Vec<i64>, d_mode: Vec<i64>, d_present: Vec<i64>,
    d_at: Vec<String>, d_has_result: Vec<i64>, d_undelivered: Vec<i64>, d_correction: Vec<i64>, d_apply: Vec<i64>,
    d_pending: Vec<i64>,
    c_after: Vec<String>, c_has_after: Vec<i64>, c_status: Vec<i64>, c_kind: Vec<i64>, c_restart: Vec<i64>,
    c_present: Vec<i64>, c_at: Vec<String>, c_covers: Vec<String>, c_has_covers: Vec<i64>,
}

// cumulative ends into a flat list -> one row per end
fn rows(flat: Vec<String>, ends: &[i64]) -> Vec<Vec<String>> {
    let mut at = 0;
    ends.iter().map(|&e| { let row = flat[at..e as usize].to_vec(); at = e as usize; row }).collect()
}

fn parse_r(w: &[&str]) -> R {
    let turn_ptrs = rows(texts(w[3]), &ints(w[2]));
    let shown = ints(w[4]);
    let shown_ptrs = shown.iter().map(|&i| turn_ptrs[i as usize].clone()).collect();
    R { turn_id: texts(w[1]), shown, anchor: texts(w[5]), queue_delivery: rows(texts(w[6]), &ints(w[7])), shown_ptrs, turn_ptrs,
        d_turn: texts(w[8]), d_id: texts(w[9]), d_origin: ints(w[10]), d_status: ints(w[11]), d_mode: ints(w[12]),
        d_present: ints(w[13]), d_at: texts(w[14]), d_has_result: ints(w[15]), d_undelivered: ints(w[16]),
        d_correction: ints(w[17]), d_apply: ints(w[18]), d_pending: ints(w[19]),
        c_after: texts(w[20]), c_has_after: ints(w[21]), c_status: ints(w[22]), c_kind: ints(w[23]), c_restart: ints(w[24]),
        c_present: ints(w[25]), c_at: texts(w[26]), c_covers: texts(w[27]), c_has_covers: ints(w[28]) }
}

macro_rules! status {
    ($m:ident, $c:expr) => { match $c { 1 => $m::Status::Running, 2 => $m::Status::Completed, _ => $m::Status::Other } };
}
macro_rules! mode {
    ($m:ident, $c:expr) => { match $c { 1 => $m::Mode::Research, 2 => $m::Mode::Generate, 3 => $m::Mode::Check, _ => $m::Mode::Other } };
}
macro_rules! kind {
    ($m:ident, $c:expr) => { match $c { 1 => $m::CompKind::Summary, _ => $m::CompKind::Other } };
}
macro_rules! span {
    ($m:ident, $r:expr) => { $r.as_ref().map(|s| $m::Span { from: s.from, to: s.to }) };
}

fn hand_time(present: i64, at: &str) -> Option<i64> { hand::time_of(if present != 0 { Some(at) } else { None }) }
fn sol_time(present: i64, at: &str) -> Option<i64> { sol::time_of(&if present != 0 { Some(at.to_string()) } else { None }) }

// one lane's pickRecords: the host steps with that lane's time_of / anchor_range, then the two picks
macro_rules! records {
    ($m:ident, $time:ident, $x:expr) => {{
        let x: &R = &$x;
        let range = if x.anchor.len() == 2 { $m::anchor_range(&x.turn_id, &x.anchor[0], &x.anchor[1]) } else { None };
        let shown_ids: Vec<String> = x.shown.iter().map(|&i| x.turn_id[i as usize].clone()).collect();
        let ds: Vec<$m::Deleg> = (0..x.d_id.len()).map(|i| $m::Deleg {
            turn_id: x.d_turn[i].clone(), id: x.d_id[i].clone(), direct: x.d_origin[i] == 1,
            status: status!($m, x.d_status[i]), mode: mode!($m, x.d_mode[i]),
            completed_ms: $time(x.d_present[i], &x.d_at[i]), has_result: x.d_has_result[i] == 1,
            undelivered: x.d_undelivered[i] == 1, correction_pending: x.d_correction[i] == 1,
            apply_scheduled: x.d_apply[i] == 1, pending_approval: x.d_pending[i] == 1,
        }).collect();
        let cs: Vec<$m::Comp> = (0..x.c_after.len()).map(|i| $m::Comp {
            after_turn_id: if x.c_has_after[i] == 1 { Some(x.c_after[i].clone()) } else { None },
            covers_turn_id: if x.c_has_covers[i] == 1 { Some(x.c_covers[i].clone()) } else { None },
            status: status!($m, x.c_status[i]), kind: kind!($m, x.c_kind[i]), restart: x.c_restart[i] == 1,
            completed_ms: $time(x.c_present[i], &x.c_at[i]),
        }).collect();
        let d = $m::pick_delegations(&shown_ids, &x.turn_id, span!($m, range), &ds, &x.queue_delivery, &x.shown_ptrs, &x.turn_ptrs);
        let c = $m::pick_compactions(&shown_ids, &x.turn_id, span!($m, range), &cs);
        format!("{}|{}|{},{},{}", join(&d), join(&c), x.d_id.len(), x.c_after.len(), range.is_some() as u8)
    }};
}

fn show_ms(v: Option<i64>) -> String { match v { None => "MIN".into(), Some(v) => v.to_string() } }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "T" => {
            let (p, t) = (w[1].parse().unwrap(), unhex(w[2]));
            format!("{}\t{}", show_ms(hand_time(p, &t)), show_ms(sol_time(p, &t)))
        }
        "A" => {
            let (a, b) = (unhex(w[1]), unhex(w[2]));
            format!("{}\t{}", hand::anchor_ok(&a, &b) as u8, sol::anchor_ok(&a, &b) as u8)
        }
        "R" => {
            let x = parse_r(&w);
            format!("{}\t{}", records!(hand, hand_time, x), records!(sol, sol_time, x))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(u: u64) -> String {
    let (a, b) = (u.wrapping_mul(0x9E3779B97F4A7C15), u.wrapping_mul(0xC2B2AE3D27D4EB4F));
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xffff, b >> 48, b & 0xffff_ffff_ffff)
}

// n records over n/4 turns: 20 shown turns at the end, an anchor range of 30 turns in the middle, ~5% pointed ids
// (every other one in its own queue row, the rest spread over the rows of the shown and range turns);
// delegations mostly delivered and completed (a few running / direct / undelivered), times distinct; compactions mostly
// completed trims after a random turn, 1/50 restarts, 1/20 summaries. All records are built before timing.
struct P {
    all: Vec<String>, shown: Vec<String>, range: (usize, usize),
    queue_delivery: Vec<Vec<String>>, shown_ptrs: Vec<Vec<String>>, turn_ptrs: Vec<Vec<String>>,
    hand_d: Vec<hand::Deleg>, hand_c: Vec<hand::Comp>, sol_d: Vec<sol::Deleg>, sol_c: Vec<sol::Comp>,
}

macro_rules! build_records {
    ($m:ident, $d:expr, $c:expr) => {{
        let d: Vec<$m::Deleg> = $d.iter().map(|x| $m::Deleg {
            turn_id: x.0.clone(), id: x.1.clone(), direct: (x.2 >> 8) % 50 == 0,
            status: status!($m, if (x.2 >> 14) % 40 == 0 { 1 } else { 2 }), mode: mode!($m, (x.2 >> 20) % 5),
            completed_ms: Some(x.3), has_result: (x.2 >> 24) % 4 != 0, undelivered: (x.2 >> 28) % 30 == 0,
            correction_pending: (x.2 >> 33) % 100 == 0, apply_scheduled: (x.2 >> 40) % 100 == 0,
            pending_approval: (x.2 >> 46) % 100 == 0,
        }).collect();
        let c: Vec<$m::Comp> = $c.iter().map(|x| $m::Comp {
            after_turn_id: Some(x.0.clone()),
            covers_turn_id: if (x.2 >> 56) % 2 == 1 { Some(x.1.clone()) } else { None },
            status: status!($m, if (x.2 >> 32) % 40 == 0 { 1 } else { 2 }),
            kind: kind!($m, ((x.2 >> 40) % 20 == 0) as u64), restart: (x.2 >> 48) % 50 == 0, completed_ms: Some(x.3),
        }).collect();
        (d, c)
    }};
}

fn records(n: usize) -> P {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let nt = (n / 4).max(60);
    let all: Vec<String> = (0..nt as u64).map(uuid).collect();
    let shown = all[nt - 20..].to_vec();
    let range = (nt / 2, nt / 2 + 29);
    let mut pointed = Vec::new();
    let t0: i64 = 1_780_000_000_000;
    let mut d: Vec<(String, String, u64, i64)> = Vec::new();
    let mut c: Vec<(String, String, u64, i64)> = Vec::new();
    for i in 0..n {
        let r = xs(&mut s);
        let id = uuid(1 << 40 | i as u64);
        if r % 20 == 0 { pointed.push(id.clone()); }
        d.push((all[(xs(&mut s) % nt as u64) as usize].clone(), id, r, t0 + i as i64 * 1000));
        let q = xs(&mut s);
        c.push((all[(q % nt as u64) as usize].clone(), all[((q >> 8) % nt as u64) as usize].clone(), q, t0 + i as i64 * 997));
    }
    let mut queue_delivery: Vec<Vec<String>> = Vec::new();
    let mut turn_ptrs: Vec<Vec<String>> = vec![Vec::new(); nt];
    for (k, id) in pointed.into_iter().enumerate() {
        if k % 2 == 0 {
            queue_delivery.push(vec![id]);
        } else {
            let j = (k / 2) % 50;
            turn_ptrs[if j < 20 { nt - 20 + j } else { range.0 + j - 20 }].push(id);
        }
    }
    let shown_ptrs = turn_ptrs[nt - 20..].to_vec();
    let (hand_d, hand_c) = build_records!(hand, d, c);
    let (sol_d, sol_c) = build_records!(sol, d, c);
    P { all, shown, range, queue_delivery, shown_ptrs, turn_ptrs, hand_d, hand_c, sol_d, sol_c }
}

macro_rules! dele {
    ($m:ident, $items:ident, $p:expr) => {{
        let p: &P = $p;
        $m::pick_delegations(&p.shown, &p.all, Some($m::Span { from: p.range.0, to: p.range.1 }), &p.$items,
            &p.queue_delivery, &p.shown_ptrs, &p.turn_ptrs)
    }};
}
macro_rules! comp {
    ($m:ident, $items:ident, $p:expr) => {{
        let p: &P = $p;
        $m::pick_compactions(&p.shown, &p.all, Some($m::Span { from: p.range.0, to: p.range.1 }), &p.$items)
    }};
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }
fn sum(v: &[usize]) -> u64 { v.iter().map(|&i| i as u64 + 1).sum::<u64>() + v.len() as u64 * 1_000_000_007 }

type Lane<'a> = (&'static str, Box<dyn Fn() -> u64 + 'a>);

// hand / pruv pairs, hand first
fn lanes(xp: &P) -> Vec<Lane<'_>> {
    vec![
        ("dele_hand", Box::new(move || sum(&dele!(hand, hand_d, black_box(xp))))),
        ("dele_pruv", Box::new(move || sum(&dele!(sol, sol_d, black_box(xp))))),
        ("comp_hand", Box::new(move || sum(&comp!(hand, hand_c, black_box(xp))))),
        ("comp_pruv", Box::new(move || sum(&comp!(sol, sol_c, black_box(xp))))),
    ]
}

fn perf(rounds: usize, n: usize) {
    let x = records(n);
    let lanes = lanes(&x);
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
    let x = records(n);
    let lanes = lanes(&x);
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
