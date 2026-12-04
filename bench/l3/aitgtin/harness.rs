#![allow(dead_code, unused_imports)]
// LMAP-DP harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes, hand and
// Pruv alternating round by round. The compiled Pruv module and the hand Rust are the two `#[path]` mods.
// A `Vec<i64>` result is a `Vec<i64>` on rs/rust and a `PruvOwned<i64>` on rs/llvm, so run.py fills the OUTIMPL slot with
// the llvm result impl. `&Vec<..>` passes as both params.
// Line formats (texts hex UTF-8, `-` the empty text; <flags> the 10 enabled flags in ENGINE_IDS order):
//   T <flags>
//   W <flags> <model> <model rows> <account model rows>          rows: `-` or `<engine>:<id>` joined by `/`
//   A <flags> <engines>   engines: 10 `<kind>:<limits>:<removed>:<state>:<avail>:<ready>:<extras>` joined by `/`,
//                         extras `-` or `<provider>.<providerInvalid>.<auth kind>` joined by `,`
// The host composes the A output from the flags (state / available / ready / readyReason override, extra kind from the
// provider flag it passed): record assembly stays on the host.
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

// lane results as slices
trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn flags(t: &str) -> Vec<i64> { t.bytes().map(|b| (b == b'1') as i64).collect() }
fn rows(t: &str) -> (Vec<String>, Vec<i64>) {
    let (mut ids, mut engines) = (Vec::new(), Vec::new());
    if t == "-" { return (ids, engines); }
    for item in t.split('/') {
        let (e, x) = item.split_once(':').unwrap();
        engines.push(e.parse().unwrap());
        ids.push(unhex(x));
    }
    (ids, engines)
}
fn joined(r: &[i64]) -> String { r.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

// One case on one lane (`$m` the module). Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        let enabled = flags(t[1]);
        match t[0] {
            "T" => joined($m::target_engine_ids(&enabled).ints()),
            "W" => {
                let model = unhex(t[2]);
                let (mi, me) = rows(t[3]);
                let (ai, ae) = rows(t[4]);
                joined($m::engines_with_model(&enabled, &model, &mi, &me, &ai, &ae).ints())
            }
            "A" => {
                let engines: Vec<Vec<&str>> = t[2].split('/').map(|e| e.split(':').collect()).collect();
                let targets = $m::target_engine_ids(&enabled);
                let mut out: Vec<String> = Vec::new();
                for &id in targets.ints() {
                    let f: &Vec<&str> = &engines[id as usize];
                    let (kind, limits, removed): (i64, i64, i64) = (f[0].parse().unwrap(), f[1].parse().unwrap(), f[2].parse().unwrap());
                    let fl = $m::default_account_flags(kind, limits, removed);
                    let state = if fl & 4 != 0 { "removed" } else { f[3] };
                    let avail = if fl & 4 != 0 { 0 } else { f[4].parse::<i64>().unwrap() };
                    let ready0 = f[5] == "1";
                    let (ready, reason) = if fl & 8 != 0 { (0, "engine-login-removed") } else if ready0 { (1, "-") } else { (0, "not-ready") };
                    let (mut pv, mut pi, mut ak) = (Vec::new(), Vec::new(), Vec::new());
                    if f[6] != "-" {
                        for x in f[6].split(',') {
                            let v: Vec<i64> = x.split('.').map(|y| y.parse().unwrap()).collect();
                            pv.push(v[0]); pi.push(v[1]); ak.push(v[2]);
                        }
                    }
                    let la = $m::extra_limits_applicable(limits, &pv, &pi, &ak);
                    let ex: Vec<String> = pv.iter().zip(la.ints()).map(|(p, l)| format!("{}.{}", if *p != 0 { "provider" } else { "extra" }, l)).collect();
                    out.push(format!("{}:default:{}:{}:{}:{}:{}:{}", id, state, avail, ((fl & 2) != 0) as i64, ready, reason,
                                     if ex.is_empty() { "-".to_string() } else { ex.join(",") }));
                }
                out.join("/")
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// engines_with_model: n model ids over the 10 engines (half engine models, half account models), all engines enabled;
// the model sits at the end of engine 3's engine-model rows and engine 8's account-model rows, so most rows are
// compared and two engines are found late.
struct WIn { enabled: Vec<i64>, model: String, mi: Vec<String>, me: Vec<i64>, ai: Vec<String>, ae: Vec<i64> }
fn perf_w(n: usize) -> WIn {
    let half = n / 2;
    let mut w = WIn { enabled: vec![1; 10], model: "gpt-5-target".to_string(), mi: Vec::new(), me: Vec::new(), ai: Vec::new(), ae: Vec::new() };
    for k in 0..half {
        let e = (k % 10) as i64;
        w.me.push(e);
        w.mi.push(if e == 3 && k + 10 >= half { w.model.clone() } else { format!("gpt-5-{:06}", k) });
        w.ae.push(e);
        w.ai.push(if e == 8 && k + 10 >= half { w.model.clone() } else { format!("gpt-5-{:06}", k) });
    }
    w
}
// extra_limits_applicable: n accounts, mixed provider / providerInvalid / auth kinds
struct XIn { pv: Vec<i64>, pi: Vec<i64>, ak: Vec<i64> }
fn perf_x(n: usize) -> XIn {
    XIn { pv: (0..n).map(|k| (k % 5 == 4) as i64).collect(), pi: (0..n).map(|k| (k % 7 == 6) as i64).collect(),
          ak: (0..n).map(|k| (k % 3) as i64).collect() }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lane {
    ($m:ident, $kind:expr, $w:expr, $x:expr, $reps:expr) => {{
        let w: &'static WIn = $w;
        let x: &'static XIn = $x;
        let reps: usize = $reps;
        let f: Box<dyn Fn() -> u64> = if $kind == "with_model" {
            Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    let r = $m::engines_with_model(&w.enabled, black_box(w.model.as_str()), &w.mi, &w.me, &w.ai, &w.ae);
                    let r = r.ints();
                    sum += r.len() as u64 + r.last().copied().unwrap_or(0) as u64;
                }
                sum
            })
        } else {
            Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    let r = $m::extra_limits_applicable(black_box(1), &x.pv, &x.pi, &x.ak);
                    let r = r.ints();
                    sum += r.iter().sum::<i64>() as u64;
                }
                sum
            })
        };
        f
    }};
}

fn perf(rounds: usize, n: usize) {
    let w: &'static WIn = Box::leak(Box::new(perf_w(n)));
    let x: &'static XIn = Box::leak(Box::new(perf_x(n)));
    let reps = (100_000 / n).max(1);
    for kind in ["with_model", "extra"] {
        let lanes = [lane!(hand, kind, w, x, reps), lane!(sol, kind, w, x, reps)];
        let (mut times, mut allocs, mut sums) = ([Vec::new(), Vec::new()], [0u64; 2], [0u64; 2]);
        for f in lanes.iter() { black_box(f()); }
        // alternate: even rounds hand first, odd rounds Pruv first
        for r in 0..rounds {
            for j in 0..2 {
                let k = if r % 2 == 0 { j } else { 1 - j };
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[k] = black_box(lanes[k]());
                times[k].push(t.elapsed().as_nanos());
                allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for (k, tag) in [(0, "hand"), (1, "pruv")] {
            let m = median(times[k].clone());
            println!("{{\"lane\":\"{kind}_{tag}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{reps},\"allocs_per_round\":{},\"check\":{}}}",
                m as f64 / reps as f64, allocs[k] / rounds as u64, sums[k]);
        }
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
