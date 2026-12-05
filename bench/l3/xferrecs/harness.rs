#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-FL harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Lists are `_` (empty) or comma-joined ints; a result is
// its comma-joined ints. Case lines (kinds / members per README.md "Entries"):
//   M table kinds members               -> pick_mask
//   E table kinds members               -> pick_each
//   T tk tm ek em dk dm ak am           -> turn_plan
//   D dk dm rk rm rtk rtm xk xm xtk xtm -> delegation_plan
//   K run contract times (0/1 lists)    -> run_keep
//   C                                   -> engine_count,worker_mode_count,table_count,field_count(-1..=16)
// The picks return Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm; both are read through `as_slice()`.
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

fn ints(w: &str) -> Vec<i64> { if w == "_" { Vec::new() } else { w.split(',').map(|x| x.parse().unwrap()).collect() } }
fn bools(w: &str) -> Vec<bool> { ints(w).iter().map(|&x| x == 1).collect() }
fn join(v: &[i64]) -> String { v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") }

macro_rules! consts {
    ($m:ident) => {{
        let mut v = vec![$m::engine_count(), $m::worker_mode_count(), $m::table_count()];
        for t in -1..=16 { v.push($m::field_count(t)); }
        join(&v)
    }};
}

macro_rules! one {
    ($m:ident, $w:expr) => {{
        let w: &Vec<&str> = &$w;
        let l: Vec<Vec<i64>> = w[1..].iter().map(|x| ints(x)).collect();
        match w[0] {
            "M" => join($m::pick_mask(l[0][0], &l[1], &l[2]).as_slice()),
            "E" => join($m::pick_each(l[0][0], &l[1], &l[2]).as_slice()),
            "T" => join($m::turn_plan(&l[0], &l[1], &l[2], &l[3], &l[4], &l[5], &l[6], &l[7]).as_slice()),
            "D" => join($m::delegation_plan(&l[0], &l[1], &l[2], &l[3], &l[4], &l[5], &l[6], &l[7], &l[8], &l[9]).as_slice()),
            "K" => {
                let (a, b, c) = (bools(w[1]), bools(w[2]), bools(w[3]));
                join($m::run_keep(&a, &b, &c).as_slice())
            }
            "C" => consts!($m),
            _ => panic!("bad case"),
        }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", one!(hand, w), one!(sol, w))
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// kinds / members of one record of `table` as the host reads a typical stored record: required fields right, optional
// fields present about half the time with the right type, 1/50 records with a broken required field
fn record(s: &mut u64, spec: &[i64], kinds: &mut Vec<i64>, members: &mut Vec<i64>) {
    let broken = xs(s) % 50 == 0;
    for (f, &w) in spec.iter().enumerate() {
        let r = xs(s);
        let required = w / 16 % 2 == 1;
        if !required && r % 2 == 0 {
            kinds.push(0);
            members.push(0);
            continue;
        }
        let (k, m) = match w % 16 {
            1 | 10 => (1, -1),
            2 | 12 => (2, 0),
            3 => (4, (r >> 8) as i64 % 2),
            4 => (4, 1),
            5 | 11 => (5, 0),
            6 => (1, (r >> 8) as i64 % (w / 32)),
            7 => (6, 1),
            8 => (6, 2),
            _ => (6, 7),
        };
        if broken && f == 0 { kinds.push(2); } else { kinds.push(k); }
        members.push(m);
    }
}

fn specs(table: i64) -> Vec<i64> {
    // the spec words of a table, copied from the hand (perf data only)
    let start: [i64; 17] = [0, 9, 22, 26, 28, 37, 40, 98, 102, 107, 118, 123, 145, 147, 151, 156, 216];
    let all: [i64; 216] = [
        17, 17, 17, 86, 18, 1, 17, 2, 5, 342, 17, 17, 54, 150, 1, 10, 1, 1, 4, 1,
        5, 7, 23, 18, 1, 7, 17, 18, 17, 17, 17, 150, 7, 3, 8, 5, 4, 17, 1, 1,
        17, 150, 17, 17, 17, 1, 11, 1, 1, 5, 5, 230, 70, 38, 1, 1, 70, 1, 8, 8,
        8, 5, 8, 8, 8, 5, 5, 4, 5, 5, 5, 5, 1, 1, 7, 2, 5, 5, 5, 5,
        5, 5, 8, 8, 8, 9, 8, 2, 5, 5, 1, 8, 2, 7, 5, 5, 8, 1, 326, 1,
        1, 1, 5, 1, 134, 1, 2, 17, 17, 17, 17, 17, 5, 1, 134, 1, 2, 1, 342, 17,
        11, 7, 2, 17, 150, 1, 17, 21, 342, 17, 1, 1, 1, 1, 5, 3, 21, 24, 11, 5,
        1, 2, 5, 7, 2, 17, 86, 1, 23, 86, 1, 17, 1, 1, 1, 1, 17, 17, 214, 182,
        17, 17, 17, 326, 1, 1, 1, 2, 12, 3, 1, 5, 1, 1, 5, 102, 1, 2, 1, 1,
        2, 134, 1, 1, 3, 3, 5, 1, 8, 1, 5, 11, 7, 2, 1, 1, 1, 1, 1, 1,
        1, 1, 5, 5, 4, 38, 70, 5, 1, 5, 8, 1, 5, 8, 8, 166,
    ];
    all[start[table as usize] as usize..start[table as usize + 1] as usize].to_vec()
}

fn many(s: &mut u64, table: i64, n: usize) -> (Vec<i64>, Vec<i64>) {
    let spec = specs(table);
    let (mut k, mut m) = (Vec::new(), Vec::new());
    for _ in 0..n { record(s, &spec, &mut k, &mut m); }
    (k, m)
}

// one stored turn: turn, execution, delivery, autoContinue kinds / members
struct Turn { t: (Vec<i64>, Vec<i64>), e: (Vec<i64>, Vec<i64>), d: (Vec<i64>, Vec<i64>), a: (Vec<i64>, Vec<i64>) }

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }
fn sum(v: &[i64]) -> u64 { v.iter().map(|&i| i as u64 + 1).sum::<u64>() + v.len() as u64 * 1_000_000_007 }

fn time(name: &str, n: usize, rounds: usize, f: &dyn Fn() -> u64) {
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

macro_rules! turns {
    ($m:ident, $ts:expr) => {{
        let mut c = 0;
        for x in $ts.iter() {
            c += sum($m::turn_plan(&x.t.0, &x.t.1, &x.e.0, &x.e.1, &x.d.0, &x.d.1, &x.a.0, &x.a.1).as_slice());
        }
        c
    }};
}

fn perf(rounds: usize, cell: &str) {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    match cell {
        // pick_each L: 100,000 attachments in one list
        "pick_each" => {
            let n = 100_000;
            let (k, m) = many(&mut s, 0, n);
            time("pick_each_hand", n, rounds, &|| sum(hand::pick_each(0, black_box(&k), black_box(&m)).as_slice()));
            time("pick_each_pruv", n, rounds, &|| sum(sol::pick_each(0, black_box(&k), black_box(&m)).as_slice()));
        }
        // turn_plan M: 1,000 chats x 200 turns (200,000 turn_plan calls)
        "turn_plan" => {
            let n = 1_000 * 200;
            let ts: Vec<Turn> = (0..n).map(|_| Turn {
                t: many(&mut s, 6, 1), e: many(&mut s, 1, 1), d: many(&mut s, 2, 1), a: many(&mut s, 3, 1),
            }).collect();
            time("turn_plan_hand", n, rounds, &|| turns!(hand, black_box(&ts)));
            time("turn_plan_pruv", n, rounds, &|| turns!(sol, black_box(&ts)));
        }
        // run_keep L: 100,000 runs
        "run_keep" => {
            let n = 100_000;
            let mut v = |p: u64| -> Vec<bool> { (0..n).map(|_| xs(&mut s) % p != 0).collect() };
            let (a, b, c) = (v(50), v(40), v(30));
            time("run_keep_hand", n, rounds, &|| sum(hand::run_keep(black_box(&a), black_box(&b), black_box(&c)).as_slice()));
            time("run_keep_pruv", n, rounds, &|| sum(sol::run_keep(black_box(&a), black_box(&b), black_box(&c)).as_slice()));
        }
        _ => panic!("cells: pick_each | turn_plan | run_keep"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
