#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-DQ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Lists are `_` (empty) or comma-joined, texts `x` + UTF-8
// hex (README.md "Entries").
//   T present text                      -> time_of
//   A a b                               -> anchor_ok
//   R <28 lists>                        -> pickRecords: `<delegation indices>|<compaction indices>|<nd>,<nc>,<anchor>`
// An R line: turn_id turn_ptr_end turn_ptr shown(indices into turns) anchor(_ or a,b) queue_ids
//   d_turn d_id d_origin d_status d_mode d_present d_at d_has_result d_undelivered d_correction d_apply d_pending
//   c_after c_has_after c_status c_kind c_restart c_present c_at c_covers c_has_covers
// The host part of an R line runs once per lane with that lane's fns: `time_of` for each completedAt, `anchor_range`
// for the anchor, the shown ids, and `pointed_ids` (queue ids + the pointer ids of the shown turns and of the anchor
// range, pickDelegations' `shown` walk). The picks return Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm; both are
// read through `as_slice()`.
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

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn ints(w: &str) -> Vec<i64> { items(w).iter().map(|x| x.parse().unwrap()).collect() }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }
fn join(v: &[i64]) -> String { v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") }

struct R {
    turn_id: Vec<String>, turn_ptr_end: Vec<i64>, turn_ptr: Vec<String>, shown: Vec<i64>, anchor: Vec<String>,
    queue_ids: Vec<String>,
    d_turn: Vec<String>, d_id: Vec<String>, d_origin: Vec<i64>, d_status: Vec<i64>, d_mode: Vec<i64>, d_present: Vec<i64>,
    d_at: Vec<String>, d_has_result: Vec<i64>, d_undelivered: Vec<i64>, d_correction: Vec<i64>, d_apply: Vec<i64>,
    d_pending: Vec<i64>,
    c_after: Vec<String>, c_has_after: Vec<i64>, c_status: Vec<i64>, c_kind: Vec<i64>, c_restart: Vec<i64>,
    c_present: Vec<i64>, c_at: Vec<String>, c_covers: Vec<String>, c_has_covers: Vec<i64>,
}

fn parse_r(w: &[&str]) -> R {
    R { turn_id: texts(w[1]), turn_ptr_end: ints(w[2]), turn_ptr: texts(w[3]), shown: ints(w[4]), anchor: texts(w[5]),
        queue_ids: texts(w[6]),
        d_turn: texts(w[7]), d_id: texts(w[8]), d_origin: ints(w[9]), d_status: ints(w[10]), d_mode: ints(w[11]),
        d_present: ints(w[12]), d_at: texts(w[13]), d_has_result: ints(w[14]), d_undelivered: ints(w[15]),
        d_correction: ints(w[16]), d_apply: ints(w[17]), d_pending: ints(w[18]),
        c_after: texts(w[19]), c_has_after: ints(w[20]), c_status: ints(w[21]), c_kind: ints(w[22]), c_restart: ints(w[23]),
        c_present: ints(w[24]), c_at: texts(w[25]), c_covers: texts(w[26]), c_has_covers: ints(w[27]) }
}

// one lane's pickRecords: the host steps with that lane's time_of / anchor_range, then the two picks
macro_rules! records {
    ($m:ident, $x:expr) => {{
        let x: &R = &$x;
        let range = if x.anchor.len() == 2 { $m::anchor_range(&x.turn_id, &x.anchor[0], &x.anchor[1]) } else { -1 };
        let shown_ids: Vec<String> = x.shown.iter().map(|&i| x.turn_id[i as usize].clone()).collect();
        let mut pointed: Vec<String> = x.queue_ids.clone();
        let mut walk: Vec<usize> = x.shown.iter().map(|&i| i as usize).collect();
        if range >= 0 {
            walk.extend((range / 4_294_967_296) as usize..=(range % 4_294_967_296) as usize);
        }
        for t in walk {
            let a = if t == 0 { 0 } else { x.turn_ptr_end[t - 1] as usize };
            pointed.extend(x.turn_ptr[a..x.turn_ptr_end[t] as usize].iter().cloned());
        }
        let d_ms: Vec<i64> = (0..x.d_id.len()).map(|i| $m::time_of(x.d_present[i], &x.d_at[i])).collect();
        let c_ms: Vec<i64> = (0..x.c_after.len()).map(|i| $m::time_of(x.c_present[i], &x.c_at[i])).collect();
        let d = $m::pick_delegations(&shown_ids, &x.turn_id, range, &x.d_turn, &x.d_id, &x.d_origin, &x.d_status, &x.d_mode,
                                     &d_ms, &x.d_has_result, &x.d_undelivered, &x.d_correction, &x.d_apply, &x.d_pending,
                                     &pointed);
        let c = $m::pick_compactions(&shown_ids, &x.turn_id, range, &x.c_after, &x.c_has_after, &x.c_status, &x.c_kind,
                                     &x.c_restart, &c_ms, &x.c_covers, &x.c_has_covers);
        format!("{}|{}|{},{},{}", join(d.as_slice()), join(c.as_slice()), x.d_id.len(), x.c_after.len(), (range >= 0) as u8)
    }};
}

fn show_ms(v: i64) -> String { if v == i64::MIN { "MIN".into() } else { v.to_string() } }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "T" => {
            let (p, t) = (w[1].parse().unwrap(), unhex(w[2]));
            format!("{}\t{}", show_ms(hand::time_of(p, &t)), show_ms(sol::time_of(p, &t)))
        }
        "A" => {
            let (a, b) = (unhex(w[1]), unhex(w[2]));
            format!("{}\t{}", hand::anchor_ok(&a, &b), sol::anchor_ok(&a, &b))
        }
        "R" => {
            let x = parse_r(&w);
            format!("{}\t{}", records!(hand, x), records!(sol, x))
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

// n records over n/4 turns: 20 shown turns at the end, an anchor range of 30 turns in the middle, ~5% pointed ids;
// delegations mostly delivered and completed (a few running / direct / undelivered), times distinct; compactions mostly
// completed trims after a random turn, 1/50 restarts, 1/20 summaries. completed_ms is computed before timing.
struct P {
    all: Vec<String>, shown: Vec<String>, range: i64, pointed: Vec<String>,
    d_turn: Vec<String>, d_id: Vec<String>, d_origin: Vec<i64>, d_status: Vec<i64>, d_mode: Vec<i64>, d_ms: Vec<i64>,
    d_has_result: Vec<i64>, d_undelivered: Vec<i64>, d_correction: Vec<i64>, d_apply: Vec<i64>, d_pending: Vec<i64>,
    c_after: Vec<String>, c_has_after: Vec<i64>, c_status: Vec<i64>, c_kind: Vec<i64>, c_restart: Vec<i64>, c_ms: Vec<i64>,
    c_covers: Vec<String>, c_has_covers: Vec<i64>,
}

fn records(n: usize) -> P {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let nt = (n / 4).max(60);
    let all: Vec<String> = (0..nt as u64).map(uuid).collect();
    let shown = all[nt - 20..].to_vec();
    let (from, to) = (nt / 2, nt / 2 + 29);
    let range = hand::anchor_range(&all, &all[from], &all[to]);
    let mut p = P { all, shown, range, pointed: vec![], d_turn: vec![], d_id: vec![], d_origin: vec![], d_status: vec![],
                    d_mode: vec![], d_ms: vec![], d_has_result: vec![], d_undelivered: vec![], d_correction: vec![],
                    d_apply: vec![], d_pending: vec![], c_after: vec![], c_has_after: vec![], c_status: vec![],
                    c_kind: vec![], c_restart: vec![], c_ms: vec![], c_covers: vec![], c_has_covers: vec![] };
    let t0: i64 = 1_780_000_000_000;
    for i in 0..n {
        let r = xs(&mut s);
        let id = uuid(1 << 40 | i as u64);
        if r % 20 == 0 { p.pointed.push(id.clone()); }
        p.d_turn.push(p.all[(xs(&mut s) % nt as u64) as usize].clone());
        p.d_id.push(id);
        p.d_origin.push(((r >> 8) % 50 == 0) as i64);
        p.d_status.push(if (r >> 14) % 40 == 0 { 1 } else { 2 });
        p.d_mode.push(((r >> 20) % 5) as i64);
        p.d_ms.push(t0 + i as i64 * 1000);
        p.d_has_result.push(((r >> 24) % 4 != 0) as i64);
        p.d_undelivered.push(((r >> 28) % 30 == 0) as i64);
        p.d_correction.push(((r >> 33) % 100 == 0) as i64);
        p.d_apply.push(((r >> 40) % 100 == 0) as i64);
        p.d_pending.push(((r >> 46) % 100 == 0) as i64);
        let q = xs(&mut s);
        p.c_after.push(p.all[(q % nt as u64) as usize].clone());
        p.c_has_after.push(1);
        p.c_status.push(if (q >> 32) % 40 == 0 { 1 } else { 2 });
        p.c_kind.push(((q >> 40) % 20 == 0) as i64);
        p.c_restart.push(((q >> 48) % 50 == 0) as i64);
        p.c_ms.push(t0 + i as i64 * 997);
        p.c_covers.push(p.all[((q >> 8) % nt as u64) as usize].clone());
        p.c_has_covers.push(((q >> 56) % 2) as i64);
    }
    p
}

macro_rules! dele {
    ($m:ident, $p:expr) => {{
        let p: &P = $p;
        $m::pick_delegations(&p.shown, &p.all, p.range, &p.d_turn, &p.d_id, &p.d_origin, &p.d_status, &p.d_mode, &p.d_ms,
                             &p.d_has_result, &p.d_undelivered, &p.d_correction, &p.d_apply, &p.d_pending, &p.pointed)
    }};
}
macro_rules! comp {
    ($m:ident, $p:expr) => {{
        let p: &P = $p;
        $m::pick_compactions(&p.shown, &p.all, p.range, &p.c_after, &p.c_has_after, &p.c_status, &p.c_kind, &p.c_restart,
                             &p.c_ms, &p.c_covers, &p.c_has_covers)
    }};
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }
fn sum(v: &[i64]) -> u64 { v.iter().map(|&i| i as u64 + 1).sum::<u64>() + v.len() as u64 * 1_000_000_007 }

fn perf(rounds: usize, n: usize) {
    let x = records(n);
    let xp = &x;
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("dele_hand", Box::new(move || sum(dele!(hand, black_box(xp)).as_slice()))),
        ("dele_pruv", Box::new(move || sum(dele!(sol, black_box(xp)).as_slice()))),
        ("comp_hand", Box::new(move || sum(comp!(hand, black_box(xp)).as_slice()))),
        ("comp_pruv", Box::new(move || sum(comp!(sol, black_box(xp)).as_slice()))),
    ];
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut s = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            s = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{s}}}",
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
