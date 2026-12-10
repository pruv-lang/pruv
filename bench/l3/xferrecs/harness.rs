#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-XV harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Packets live only here: a record list is `_` (empty) or
// comma-joined `kind.one_of.bits` values (kind = index of the Kind variant, one_of -1 = None, bits 1 is_true, 2 all_str,
// 4 all_obj, 8 all_act). Case lines (README.md "Entries"):
//   M table fields                                       -> pick_mask      N | S<bits>
//   E table fields                                       -> pick_each      <index>:<bits>;...
//   T turn execution delivery auto_continue              -> turn_plan      X | V <turn> <p><u> <group> <group> <group>
//   D delegation requested target direct direct_target   -> delegation_plan X | V <flags> <group> x4
//   K run contract times (0/1 strings or _)              -> run_keep       i,j,k
//   C                                                    -> engine, worker mode, table counts, field_count per table
// A group prints <keep>:<bits>.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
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

fn bools(w: &str) -> Vec<bool> { if w == "_" { Vec::new() } else { w.chars().map(|c| c == '1').collect() } }
fn bits(v: &[bool]) -> String { v.iter().map(|&b| if b { '1' } else { '0' }).collect() }

// (kind, one_of, bits) of every value in a record list
fn raw(w: &str) -> Vec<(u8, i64, u8)> {
    if w == "_" { return Vec::new(); }
    w.split(',').map(|x| {
        let mut p = x.split('.');
        let mut n = || p.next().unwrap().parse::<i64>().unwrap();
        let (k, o, b) = (n(), n(), n());
        (k as u8, o, b as u8)
    }).collect()
}

macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::$m as m;
            use super::{bits, bools, raw};

            pub fn table(i: usize) -> m::Table {
                use m::Table::*;
                [Attachment, Execution, TurnDelivery, AutoContinue, Steer, SteerCut, Turn, Target, Requested, Direct,
                 PriorUsage, Run, Launch, Contract, Times, Delegation][i]
            }

            pub fn val(k: u8, o: i64, b: u8) -> m::FieldVal {
                use m::Kind::*;
                m::FieldVal {
                    kind: [Absent, Str, Num, NonFinite, Bool, Obj, Arr, Null][k as usize],
                    one_of: if o < 0 { None } else { Some(o as usize) },
                    is_true: b & 1 != 0, all_str: b & 2 != 0, all_obj: b & 4 != 0, all_act: b & 8 != 0,
                }
            }

            pub fn vals(w: &str) -> Vec<m::FieldVal> { raw(w).into_iter().map(|(k, o, b)| val(k, o, b)).collect() }

            fn group(g: &m::Group) -> String { format!("{}:{}", g.keep as u8, bits(g.flags.as_slice())) }

            pub fn case(w: &[&str]) -> String {
                match w[0] {
                    "M" => match m::pick_mask(table(w[1].parse().unwrap()), &vals(w[2])) {
                        None => "N".to_string(),
                        Some(f) => format!("S{}", bits(f.as_slice())),
                    },
                    "E" => m::pick_each(table(w[1].parse().unwrap()), &vals(w[2])).iter()
                        .map(|k| format!("{}:{}", k.index, bits(k.keep.as_slice()))).collect::<Vec<_>>().join(";"),
                    "T" => {
                        let p = m::turn_plan(&vals(w[1]), &vals(w[2]), &vals(w[3]), &vals(w[4]));
                        format!("{} {} {}{} {} {} {}", if p.valid { "V" } else { "X" }, bits(p.turn.as_slice()),
                            p.progress_default as u8, p.usage_default as u8, group(&p.execution), group(&p.delivery),
                            group(&p.auto_continue))
                    }
                    "D" => {
                        let p = m::delegation_plan(&vals(w[1]), &vals(w[2]), &vals(w[3]), &vals(w[4]), &vals(w[5]));
                        format!("{} {} {} {} {} {}", if p.valid { "V" } else { "X" }, bits(p.delegation.as_slice()),
                            group(&p.requested), group(&p.requested_target), group(&p.direct), group(&p.direct_target))
                    }
                    "K" => m::run_keep(&bools(w[1]), &bools(w[2]), &bools(w[3])).iter().map(|i| i.to_string())
                        .collect::<Vec<_>>().join(","),
                    "C" => {
                        let mut v = vec![m::engine_count(), m::worker_mode_count(), m::table_count()];
                        for t in 0..16 { v.push(m::field_count(table(t))); }
                        v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")
                    }
                    _ => panic!("bad case"),
                }
            }
        }
    };
}
lane!(hand_lane, hand);
lane!(sol_lane, sol);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", hand_lane::case(&w), sol_lane::case(&w))
}

// ---------------------------------------------------------------- perf (smoke)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// required fields and oneOf sizes of the perf tables (perf data only): per field (check class, required)
// class: 0 string, 1 number, 2 bool, 3 true, 4 object, 5..=7 list of string / object / activity, 10+n oneOf of n
const ATTACHMENT: &[(u8, bool)] = &[(0, true), (0, true), (0, true), (12, true), (1, true), (0, false), (0, true), (1, false), (4, false)];

// one record as the host reads a typical stored record: required fields right, optional fields present about half the
// time with the right type, 1/50 records with a broken first field
fn record(s: &mut u64, spec: &[(u8, bool)], out: &mut Vec<(u8, i64, u8)>) {
    let broken = xs(s) % 50 == 0;
    for (f, &(class, required)) in spec.iter().enumerate() {
        let r = xs(s);
        if !required && r % 2 == 0 {
            out.push((0, -1, 0));
            continue;
        }
        let v = match class {
            0 => (1, -1, 0),
            1 => (2, -1, 0),
            2 => (4, -1, ((r >> 8) & 1) as u8),
            3 => (4, -1, 1),
            4 => (5, -1, 0),
            5 => (6, -1, 2),
            6 => (6, -1, 4),
            7 => (6, -1, 14),
            n => (1, ((r >> 8) % (n as u64 - 10)) as i64, 0),
        };
        out.push(if broken && f == 0 { (2, -1, 0) } else { v });
    }
}

// the turn, execution, delivery and autoContinue field classes (perf data only; same tables as the hand)
fn turn_specs() -> (Vec<(u8, bool)>, Vec<(u8, bool)>, Vec<(u8, bool)>, Vec<(u8, bool)>) {
    (
        vec![(0, true), (14, true), (0, true), (0, true), (0, true), (0, false), (4, false), (0, false), (0, false), (4, false), (4, false), (17, false), (12, false), (11, false), (0, false), (0, false), (12, false), (0, false), (6, false), (6, false), (6, false), (4, false), (6, false), (6, false), (6, false), (4, false), (4, false), (3, false), (4, false), (4, false), (4, false), (4, false), (0, false), (0, false), (5, false), (1, false), (4, false), (4, false), (4, false), (4, false), (4, false), (4, false), (6, false), (6, false), (6, false), (7, false), (6, false), (1, false), (4, false), (4, false), (0, false), (6, false), (1, false), (5, false), (4, false), (4, false), (6, false), (0, false), (6, false)],
        vec![(20, true), (0, true), (0, true), (11, true), (14, true), (0, false), (0, false), (0, false), (0, false), (3, false), (0, false), (4, false), (5, false)],
        vec![(5, true), (1, true), (0, false), (5, false)],
        vec![(0, true), (1, true)],
    )
}

fn many(s: &mut u64, spec: &[(u8, bool)], n: usize) -> Vec<(u8, i64, u8)> {
    let mut out = Vec::with_capacity(spec.len() * n);
    for _ in 0..n { record(s, spec, &mut out); }
    out
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time(name: &str, n: usize, rounds: usize, f: &dyn Fn() -> u64) {
    black_box(f());
    let mut times = Vec::new();
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let live0 = LIVE.load(Ordering::Relaxed);
    PEAK.store(live0, Ordering::Relaxed);
    let mut s = 0;
    for _ in 0..rounds {
        let t = Instant::now();
        s = black_box(f());
        times.push(t.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds;
    let peak = PEAK.load(Ordering::Relaxed) - live0;
    let m = median(times);
    println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"peak_heap\":{peak},\"check\":{s}}}",
        m as f64 / n as f64);
}

fn sum_bits(v: &[bool]) -> u64 { v.iter().fold(7u64, |h, &b| h.wrapping_mul(31).wrapping_add(b as u64)) }

macro_rules! perf_lane {
    ($name:ident, $m:ident, $lane:ident, $label:expr) => {
        fn $name(cell: &str, rounds: usize) {
            let mut s: u64 = 0x2545F4914F6CDD1D;
            let build = |r: Vec<(u8, i64, u8)>| -> Vec<$m::FieldVal> { r.into_iter().map(|(k, o, b)| $lane::val(k, o, b)).collect() };
            match cell {
                // pick_each L: 100,000 attachments in one list
                "pick_each" => {
                    let n = 100_000;
                    let f = build(many(&mut s, ATTACHMENT, n));
                    time(concat!("pick_each_", $label), n, rounds, &|| {
                        let kept = $m::pick_each($m::Table::Attachment, black_box(&f));
                        kept.iter().fold(kept.len() as u64, |h, k| h.wrapping_mul(31).wrapping_add(k.index as u64 ^ sum_bits(k.keep.as_slice())))
                    });
                }
                // turn_plan M: 1,000 chats x 200 turns (200,000 turn_plan calls)
                "turn_plan" => {
                    let n = 1_000 * 200;
                    let (turn, exec, delivery, auto) = turn_specs();
                    let ts: Vec<[Vec<$m::FieldVal>; 4]> = (0..n).map(|_| [
                        build(many(&mut s, &turn, 1)), build(many(&mut s, &exec, 1)),
                        build(many(&mut s, &delivery, 1)), build(many(&mut s, &auto, 1)),
                    ]).collect();
                    time(concat!("turn_plan_", $label), n, rounds, &|| {
                        let mut h = 0u64;
                        for x in black_box(&ts).iter() {
                            let p = $m::turn_plan(&x[0], &x[1], &x[2], &x[3]);
                            h = h.wrapping_mul(31).wrapping_add(sum_bits(p.turn.as_slice()) ^ p.valid as u64
                                ^ (p.progress_default as u64) << 1 ^ (p.usage_default as u64) << 2
                                ^ sum_bits(p.execution.flags.as_slice()) ^ (p.execution.keep as u64) << 3
                                ^ sum_bits(p.delivery.flags.as_slice()) ^ (p.delivery.keep as u64) << 4
                                ^ sum_bits(p.auto_continue.flags.as_slice()) ^ (p.auto_continue.keep as u64) << 5);
                        }
                        h
                    });
                }
                // run_keep L: 100,000 runs
                "run_keep" => {
                    let n = 100_000;
                    let mut v = |p: u64| -> Vec<bool> { (0..n).map(|_| xs(&mut s) % p != 0).collect() };
                    let (a, b, c) = (v(50), v(40), v(30));
                    time(concat!("run_keep_", $label), n, rounds, &|| {
                        let k = $m::run_keep(black_box(&a), black_box(&b), black_box(&c));
                        k.iter().fold(k.len() as u64, |h, &i| h.wrapping_mul(31).wrapping_add(i as u64))
                    });
                }
                _ => panic!("cells: pick_each | turn_plan | run_keep"),
            }
        }
    };
}
perf_lane!(perf_hand, hand, hand_lane, "hand");
perf_lane!(perf_pruv, sol, sol_lane, "pruv");

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        // one lane per process, so max RSS is per lane
        "perf" => match args[4].as_str() {
            "hand" => perf_hand(&args[3], args[2].parse().unwrap()),
            _ => perf_pruv(&args[3], args[2].parse().unwrap()),
        },
        _ => panic!("usage: cases <file> | perf <rounds> <cell> <hand|pruv>"),
    }
}
