#![allow(dead_code, unused_imports)]
// LMAP-FM harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <calls> <file>` times both lanes
// over the file's M, D and Q lines (every mode / kind / stamp mix of the generated cases, cycled to `calls`).
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. The `Vec<i64>` results (requested_mask,
// delegation_minutes) are a `Vec` on rs/rust and a `PruvOwned<i64>` on rs/llvm, so run.py fills the OUTIMPL slot.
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

trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn text(&mut self) -> String { unhex(self.next()) }
}

struct Q { mode: i64, target: bool, role: bool, folder: String, folder_text: bool, kind: i64 }
fn parse_q(t: &mut Toks) -> Q {
    Q { mode: t.int(), target: t.flag(), role: t.flag(), folder: t.text(), folder_text: t.flag(), kind: t.int() }
}
struct M { deadline: String, has_deadline: bool, created: String, mode: i64, has_timeout: bool, timeout: i64, now: i64 }
fn parse_m(t: &mut Toks) -> M {
    M {
        deadline: t.text(), has_deadline: t.flag(), created: t.text(), mode: t.int(), has_timeout: t.flag(),
        timeout: t.int(), now: t.int(),
    }
}
struct D { mode: i64, kind: i64, value: i64 }
fn parse_d(t: &mut Toks) -> D { D { mode: t.int(), kind: t.int(), value: t.int() } }

macro_rules! call_q {
    ($m:ident, $a:expr) => {{ let a: &Q = $a; $m::requested_mask(a.mode, a.target, a.role, &a.folder, a.folder_text, a.kind) }};
}
macro_rules! call_m {
    ($m:ident, $a:expr) => {{
        let a: &M = $a;
        $m::remaining_ms(&a.deadline, a.has_deadline, &a.created, a.mode, a.has_timeout, a.timeout, a.now)
    }};
}
macro_rules! call_d {
    ($m:ident, $a:expr) => {{ let a: &D = $a; $m::delegation_minutes(a.mode, a.kind, a.value) }};
}

fn join(v: &[i64]) -> String { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

// One case on one lane. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "C" => format!("{},{},{},{}", $m::delegation_timeout_default(), $m::check_timeout_default(),
                           $m::delegation_timeout_max(), $m::write_timeout_default()),
            "W" => { let (mode, has, v) = (t.int(), t.flag(), t.int()); $m::worker_minutes(mode, has, v).to_string() }
            "Q" => join(call_q!($m, &parse_q(&mut t)).ints()),
            "M" => match call_m!($m, &parse_m(&mut t)) { Some(v) => v.to_string(), None => "N".into() },
            "G" => {
                let (at, has, now) = (t.text(), t.flag(), t.int());
                $m::guard_delay(&at, has, now).to_string()
            }
            "D" => join(call_d!($m, &parse_d(&mut t)).ints()),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
struct Inputs { q: Vec<Q>, m: Vec<M>, d: Vec<D> }
fn inputs(file: &str) -> Inputs {
    let text = std::fs::read_to_string(file).unwrap();
    let (mut q, mut m, mut d) = (Vec::new(), Vec::new(), Vec::new());
    for line in text.lines() {
        let mut t = Toks { t: line.split(' ').collect(), k: 0 };
        match t.next() {
            "Q" => q.push(parse_q(&mut t)),
            "M" => m.push(parse_m(&mut t)),
            "D" => d.push(parse_d(&mut t)),
            _ => {}
        }
    }
    Inputs { q, m, d }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $inp:expr, $calls:expr, $tag:literal) => {{
        let inp: &'static Inputs = $inp;
        let calls: usize = $calls;
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("remaining_ms_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                let n = inp.m.len();
                for k in 0..calls {
                    sum = sum.wrapping_add(match call_m!($m, black_box(&inp.m[k % n])) { Some(v) => v as u64, None => 7 });
                }
                sum
            })),
            (format!("delegation_minutes_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                let n = inp.d.len();
                for k in 0..calls {
                    let r = call_d!($m, black_box(&inp.d[k % n]));
                    let s = r.ints();
                    sum += s[0] as u64 * 3 + s[1] as u64;
                }
                sum
            })),
            (format!("requested_mask_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                let n = inp.q.len();
                for k in 0..calls {
                    let r = call_q!($m, black_box(&inp.q[k % n]));
                    sum = sum.wrapping_add(r.ints().iter().fold(0u64, |a, &v| a * 5 + (v + 1) as u64));
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, calls: usize, file: &str) {
    let inp: &'static Inputs = Box::leak(Box::new(inputs(file)));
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
