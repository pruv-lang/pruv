#![allow(dead_code, unused_imports)]
// LMAP-DI harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <calls> <file>` times both lanes
// over the file's R and F lines (every status/stamp mix of the generated cases, cycled to `calls`).
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. The `Vec<i64>` result of undo_sources is a `Vec`
// on rs/rust and a `PruvOwned<i64>` on rs/llvm, so run.py fills the OUTIMPL slot with the llvm impl.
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

// The index list result on a lane.
trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { if s.is_empty() { "-".into() } else { s.bytes().map(|b| format!("{b:02x}")).collect() } }
fn join(v: Vec<String>) -> String { if v.is_empty() { "_".into() } else { v.join(",") } }

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn text(&mut self) -> String { unhex(self.next()) }
    // `0 -` is unset (None), `1 <hex>` a set text
    fn opt_text(&mut self) -> Option<String> { let set = self.int() != 0; let raw = unhex(self.next()); if set { Some(raw) } else { None } }
    fn ints(&mut self) -> Vec<i64> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(|v| v.parse().unwrap()).collect() } }
    fn texts(&mut self) -> Vec<String> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(unhex).collect() } }
}

struct U { expired: bool, kind: Vec<i64>, stage: Vec<i64>, file_end: Vec<i64>, file_result: Vec<i64> }
fn parse_u(t: &mut Toks) -> U {
    U { expired: t.flag(), kind: t.ints(), stage: t.ints(), file_end: t.ints(), file_result: t.ints() }
}
struct R {
    item_status: i64, has_write: bool, status: i64, place: bool, pid: bool, unknown: bool, completed: Option<String>,
    removed_at: Option<String>, reason: i64, files_len: i64, files_error: bool, blocked: bool, outcome_kind: i64,
    outcome_at: Option<String>, other_status: Vec<i64>, other_pid: Vec<i64>, other_unknown: Vec<i64>, op_stage: Vec<i64>,
    now: i64, hold: i64,
}
fn parse_r(t: &mut Toks) -> R {
    R {
        item_status: t.int(), has_write: t.flag(), status: t.int(), place: t.flag(), pid: t.flag(), unknown: t.flag(),
        completed: t.opt_text(), removed_at: t.opt_text(), reason: t.int(), files_len: t.int(), files_error: t.flag(),
        blocked: t.flag(), outcome_kind: t.int(), outcome_at: t.opt_text(), other_status: t.ints(), other_pid: t.ints(),
        other_unknown: t.ints(), op_stage: t.ints(), now: t.int(), hold: t.int(),
    }
}
struct F {
    item_status: i64, has_write: bool, base: String, outcome_kind: i64, outcome_at: String, undo_expired: bool,
    status: Vec<i64>, place: Vec<i64>, pid: Vec<i64>, unknown: Vec<i64>, completed: Vec<String>, removed_at: Vec<String>,
    reason: Vec<i64>, files_len: Vec<i64>, files_error: Vec<i64>, blocked: Vec<i64>, id: Vec<String>, start: Vec<String>,
    after: Vec<String>, op_kind: Vec<i64>, op_stage: Vec<i64>, op_attempt: Vec<String>, op_before: Vec<String>,
    op_after: Vec<String>, file_end: Vec<i64>, file_result: Vec<i64>, file_merged: Vec<i64>, now: i64,
}
fn parse_f(t: &mut Toks) -> F {
    F {
        item_status: t.int(), has_write: t.flag(), base: t.text(), outcome_kind: t.int(), outcome_at: t.text(),
        undo_expired: t.flag(), status: t.ints(), place: t.ints(), pid: t.ints(), unknown: t.ints(), completed: t.texts(),
        removed_at: t.texts(), reason: t.ints(), files_len: t.ints(), files_error: t.ints(), blocked: t.ints(),
        id: t.texts(), start: t.texts(), after: t.texts(), op_kind: t.ints(), op_stage: t.ints(), op_attempt: t.texts(),
        op_before: t.texts(), op_after: t.texts(), file_end: t.ints(), file_result: t.ints(), file_merged: t.ints(),
        now: t.int(),
    }
}

macro_rules! call_r {
    ($m:ident, $a:expr) => {{
        let a: &R = $a;
        $m::released_checkpoint_attempt(a.item_status, a.has_write, a.status, a.place, a.pid, a.unknown, &a.completed,
            &a.removed_at, a.reason, a.files_len, a.files_error, a.blocked, a.outcome_kind, &a.outcome_at, &a.other_status,
            &a.other_pid, &a.other_unknown, &a.op_stage, a.now, a.hold)
    }};
}
macro_rules! call_f {
    ($m:ident, $a:expr) => {{
        let a: &F = $a;
        $m::referenced_checkpoints(a.item_status, a.has_write, &a.base, a.outcome_kind, &a.outcome_at, a.undo_expired,
            &a.status, &a.place, &a.pid, &a.unknown, &a.completed, &a.removed_at, &a.reason, &a.files_len, &a.files_error,
            &a.blocked, &a.id, &a.start, &a.after, &a.op_kind, &a.op_stage, &a.op_attempt, &a.op_before, &a.op_after,
            &a.file_end, &a.file_result, &a.file_merged, a.now)
    }};
}

// One case on one lane. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "K" => $m::checkpoint_keep_requests().to_string(),
            "H" => $m::released_hold_ms().to_string(),
            "U" => {
                let a = parse_u(&mut t);
                let r = $m::undo_sources(a.expired, &a.kind, &a.stage, &a.file_end, &a.file_result);
                join(r.ints().iter().map(|v| v.to_string()).collect())
            }
            "R" => (call_r!($m, &parse_r(&mut t)) as i64).to_string(),
            "F" => join(call_f!($m, &parse_f(&mut t)).iter().map(|s| hex(s)).collect()),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
struct Inputs { r: Vec<R>, f: Vec<F> }
fn inputs(file: &str) -> Inputs {
    let text = std::fs::read_to_string(file).unwrap();
    let (mut r, mut f) = (Vec::new(), Vec::new());
    for line in text.lines() {
        let mut t = Toks { t: line.split(' ').collect(), k: 0 };
        match t.next() {
            "R" => r.push(parse_r(&mut t)),
            "F" => f.push(parse_f(&mut t)),
            _ => {}
        }
    }
    Inputs { r, f }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $inp:expr, $calls:expr, $tag:literal) => {{
        let inp: &'static Inputs = $inp;
        let calls: usize = $calls;
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("released_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                let n = inp.r.len();
                for k in 0..calls {
                    sum += call_r!($m, black_box(&inp.r[k % n])) as u64 * (k as u64 & 7);
                }
                sum
            })),
            (format!("referenced_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                let n = inp.f.len();
                for k in 0..calls {
                    let ids = call_f!($m, black_box(&inp.f[k % n]));
                    sum += ids.len() as u64 + ids.iter().map(|s| s.len() as u64).sum::<u64>();
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, calls: usize, file: &str) {
    let inp: &'static Inputs = Box::leak(Box::new(inputs(file)));
    // hand and Pruv alternate: released_hand, released_pruv, referenced_hand, referenced_pruv
    let all: Vec<_> = lanes!(hand, inp, calls, "hand").into_iter().zip(lanes!(sol, inp, calls, "pruv"))
        .flat_map(|(h, p)| [h, p]).collect();
    for (name, f) in all.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{calls}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <calls> <file>"),
    }
}
