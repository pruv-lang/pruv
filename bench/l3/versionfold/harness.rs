#![allow(dead_code, unused_imports)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        System.dealloc(p, layout)
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(p, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

type Columns = [Vec<i64>; 20];
type Content = [i64; 3];

trait Values { fn slice(&self) -> &[i64]; }
impl Values for Vec<i64> { fn slice(&self) -> &[i64] { self.as_slice() } }
#[cfg(llvm)]
impl Values for pruv::pruv_owned::PruvOwned<i64> {
    fn slice(&self) -> &[i64] { self.as_slice() }
}

trait Lane {
    fn fold(c: &Columns, counted: i64) -> impl Values;
    fn merge(ats: &Vec<String>, firsts: &Vec<String>, states: &[i64]) -> impl Values;
    fn now(has_newest: bool, latest: Content, disk: Content, app: bool) -> i64;
    fn fill(pred: i64, removed: i64) -> bool;
    fn same(a: Content, b: Content) -> bool;
    fn sources(a: i64, b: i64) -> i64;
    fn request(before: i64, cur: i64, same: bool) -> i64;
}

macro_rules! lane {
    ($name:ident, $module:ident) => {
        struct $name;
        impl Lane for $name {
            fn fold(c: &Columns, counted: i64) -> impl Values {
                $module::fold_plan(
                    &c[0], &c[1], &c[2], &c[3], &c[4], &c[5], &c[6], &c[7], &c[8], &c[9], &c[10], &c[11], &c[12], &c[13], &c[14], &c[15], &c[16], &c[17], &c[18], &c[19], counted,
                )
            }
            fn merge(ats: &Vec<String>, firsts: &Vec<String>, states: &[i64]) -> impl Values {
                $module::merge_versions(ats, firsts, states)
            }
            fn now(has_newest: bool, [l, ll, lh]: Content, [d, dl, dh]: Content, app: bool) -> i64 {
                $module::now_rules(has_newest, l, ll != 0, lh, d, dl != 0, dh, app)
            }
            fn fill(pred: i64, removed: i64) -> bool { $module::fill_count(pred, removed) }
            fn same([a, al, ah]: Content, [b, bl, bh]: Content) -> bool {
                $module::same_content(a, al != 0, ah, b, bl != 0, bh)
            }
            fn sources(a: i64, b: i64) -> i64 { $module::source_take(a, b) }
            fn request(before: i64, cur: i64, same: bool) -> i64 {
                $module::request_kind(before, cur, same)
            }
        }
    };
}
lane!(Hand, hand);
#[cfg(not(hand_only))]
lane!(Pruv, pruv);

struct Words<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Words<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn content(&mut self) -> Content { std::array::from_fn(|_| self.int()) }
}

struct Record {
    id: i64,
    at: String,
    pred_id: i64,
    pred_at: String,
    found: bool,
    removed: i64,
}

struct Line {
    id: i64,
    kind: i64,
    flags: i64,
    state: i64,
    counts: bool,
    sources: Vec<i64>,
}

impl Line {
    fn encode(&self, out: &mut Vec<i64>) {
        out.extend([self.id, self.kind, self.flags, self.state, self.counts.into(), self.counts.into(), self.sources.len() as i64]);
        out.extend(&self.sources);
    }
}

fn listing<L: Lane>(w: &mut Words) -> Vec<i64> {
    let has_newest = w.int() != 0;
    let latest = w.content();
    let disk = w.content();
    let app_hit = w.int() != 0;
    let keys = w.int();
    let mut more = false;
    let mut counted = 0;
    let mut lines = Vec::new();
    let mut ats = Vec::new();
    let mut source_limits = Vec::new();
    let mut firsts = Vec::new();
    let mut first_ats = Vec::new();
    let mut first_states = Vec::new();
    for _ in 0..keys {
        let n = w.int() as usize;
        more |= n >= 2000;
        let mut columns: Columns = std::array::from_fn(|_| Vec::with_capacity(n));
        let mut records = Vec::with_capacity(n);
        for _ in 0..n {
            records.push(Record {
                id: w.int(), at: w.word().to_owned(),
                pred_id: w.int(), pred_at: w.word().to_owned(),
                found: w.int() != 0, removed: w.int(),
            });
            for column in &mut columns {
                column.push(w.int());
            }
        }
        let plan = L::fold(&columns, counted);
        let plan = plan.slice();
        let groups = plan[0] as usize;
        more |= plan[1] != 0;
        counted = plan[3];
        let start = lines.len();
        for row in plan[4 + n..].chunks_exact(5) {
            let head = row[0] as usize;
            let record = &records[head];
            let counts = row[4] != 0 && record.found && L::fill(columns[14][head], record.removed);
            lines.push(Line {
                id: record.id, kind: row[1], flags: row[2], state: columns[11][head],
                counts, sources: Vec::with_capacity(row[3] as usize),
            });
            ats.push(record.at.clone());
            source_limits.push(row[3] as usize);
        }
        assert_eq!(lines.len(), start + groups);
        for (i, &group) in plan[4..4 + n].iter().enumerate() {
            if group >= 0 && columns[8][i] == 2 {
                let sources = &mut lines[start + group as usize].sources;
                if sources.len() < source_limits[start + group as usize] {
                    sources.push(records[i].id);
                }
            }
        }
        match plan[2] {
            -2 => {
                firsts.push(records[0].id);
                first_ats.push(records[0].at.clone());
                first_states.push(columns[11][0]);
            }
            -1 => {}
            base => {
                let i = base as usize;
                firsts.push(records[i].pred_id);
                first_ats.push(records[i].pred_at.clone());
                first_states.push(columns[14][i]);
            }
        }
    }

    let merge = L::merge(&ats, &first_ats, &first_states);
    let merge = merge.slice();
    more |= merge[0] != 0;
    let now = L::now(has_newest, latest, disk, app_hit);
    let mut out = vec![more.into(), (now & 8 != 0).into(), (now & 16 != 0).into()];
    if now & 8 != 0 {
        Line { id: 0, kind: 6, flags: now & 24, state: 1 - (now & 1), counts: false, sources: vec![] }.encode(&mut out);
    }
    for &index in &merge[2..] {
        lines[index as usize].encode(&mut out);
    }
    if merge[1] >= 0 {
        Line { id: firsts[merge[1] as usize], kind: 5, flags: 0, state: 0, counts: false, sources: vec![] }.encode(&mut out);
    }
    out
}

fn run_case<L: Lane>(line: &str) -> String {
    let mut words = Words(line.split_whitespace());
    let result = match words.word() {
        "list" => listing::<L>(&mut words),
        "same" => vec![L::same(words.content(), words.content()).into()],
        "source" => vec![L::sources(words.int(), words.int())],
        "request" => {
            let before = words.content();
            let cur = words.content();
            vec![L::request(before[0], cur[0], L::same(before, cur))]
        }
        _ => panic!("unknown case command"),
    };
    assert!(words.0.next().is_none());
    result.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let hand = run_case::<Hand>(&line);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{hand}|{}", run_case::<Pruv>(&line));
    }
}

fn measure<T>(reps: usize, mut run: impl FnMut() -> T) -> (u128, u64) {
    let allocs_before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..reps {
        black_box(run());
    }
    (start.elapsed().as_nanos(), ALLOCS.load(Ordering::Relaxed) - allocs_before)
}

#[cfg(not(hand_only))]
fn sample<H: Values, P: Values>(cell: &str, rounds: usize, reps: usize, mut hand: impl FnMut() -> H, mut pruv: impl FnMut() -> P) {
    assert_eq!(hand().slice(), pruv().slice());
    for round in 0..rounds {
        let (h, p);
        if round % 2 == 0 {
            h = measure(reps, &mut hand);
            p = measure(reps, &mut pruv);
        } else {
            p = measure(reps, &mut pruv);
            h = measure(reps, &mut hand);
        }
        for (lane, (ns, allocs)) in [("hand", h), ("pruv", p)] {
            println!("{cell} {lane} {ns} {allocs}");
        }
    }
}

#[cfg(not(hand_only))]
fn perf(rounds: usize, reps: usize) {
    for (cell, n) in [("fold-M", 200), ("fold-L", 2000)] {
        let fields = [1, 1, 0, 0, 0, 1, 1, 0, 2, 1, 0, 0, 0, 1, 1, 0, -1, 0, 0, 2];
        let columns = std::array::from_fn(|i| vec![fields[i]; n]);
        sample(cell, rounds, reps, || Hand::fold(black_box(&columns), 0), || Pruv::fold(black_box(&columns), 0));
    }
    let ats: Vec<_> = (0..1000).map(|i| format!("2026-01-01T00:00:00.{:03}Z", i * 137 % 1000)).collect();
    let firsts = Vec::new();
    sample("merge-L", rounds, reps, || Hand::merge(black_box(&ats), &firsts, &[]), || Pruv::merge(black_box(&ats), &firsts, &[]));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases | perf <rounds> <reps>"),
    }
}
