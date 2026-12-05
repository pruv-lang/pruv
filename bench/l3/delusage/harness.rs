#![allow(dead_code, unused_imports, unused_mut)]
// LMAP-FD harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes on usage_sum
// (L 100,000 rows), cost_sum (L 100,000 rows) and group_slots (M 1,000 sessions of 200 turns) over seeded inputs.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. The `[i64]` / `Vec<i64>` results are a `Vec`
// on rs/rust and a `PruvOwned<i64>` on rs/llvm, so run.py fills the OUTIMPL slot with the llvm impl.
// The macros are the host glue (README "Host"): read the records into columns, flatten the executions in the TS order
// (priors before the attempt / item flag), and print the result objects from the slot columns; the same glue runs on
// both lanes, only the entries differ.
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
fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn text(&mut self) -> String { unhex(self.next()) }
}

const ENGINES: [&str; 5] = ["claude", "codex", "grok", "agy", "kiro"];
const ROLES: [&str; 4] = ["research", "implement", "review", "none"];
const WRITE: i64 = 1;

// One usage execution (run.py exec_tokens order).
#[derive(Clone)]
struct Ex { has_engine: i64, engine: i64, has_acc: i64, acc: String, name: String, usage: i64, input: i64, cached: i64,
            output: i64, has_cw: i64, cw: i64, has_cost: i64, micros: i64 }
fn parse_ex(t: &mut Toks) -> Ex {
    Ex { has_engine: t.int(), engine: t.int(), has_acc: t.int(), acc: t.text(), name: t.text(), usage: t.int(), input: t.int(),
         cached: t.int(), output: t.int(), has_cw: t.int(), cw: t.int(), has_cost: t.int(), micros: t.int() }
}
fn parse_exs(t: &mut Toks) -> Vec<Ex> { let n = t.int(); (0..n).map(|_| parse_ex(t)).collect() }

struct Att { status: i64, started: i64, models: i64, priors: Vec<Ex>, own: Ex }
struct Del { mode: i64, status: i64, role: i64, priors: Vec<Ex>, own: Ex, atts: Vec<Att> }
fn parse_del(t: &mut Toks) -> Del {
    let (mode, status, role) = (t.int(), t.int(), t.int());
    let priors = parse_exs(t);
    let own = parse_ex(t);
    let n = t.int();
    let atts = (0..n).map(|_| {
        let (status, started, models) = (t.int(), t.int(), t.int());
        let priors = parse_exs(t);
        Att { status, started, models, priors, own: parse_ex(t) }
    }).collect();
    Del { mode, status, role, priors, own, atts }
}

struct Turn { copied: i64, imported: i64, has_engine: i64, engine: i64, pending: i64, app_exit: i64, status: i64,
              usage: i64, input: i64, cached: i64, output: i64, has_cost: i64, micros: i64 }
fn parse_turn(t: &mut Toks) -> Turn {
    Turn { copied: t.int(), imported: t.int(), has_engine: t.int(), engine: t.int(), pending: t.int(), app_exit: t.int(),
           status: t.int(), usage: t.int(), input: t.int(), cached: t.int(), output: t.int(), has_cost: t.int(), micros: t.int() }
}

fn opt(set: i64, v: i64) -> String { if set != 0 { v.to_string() } else { "-".into() } }
fn first_of(slots: &[i64]) -> Vec<usize> {
    let mut f: Vec<usize> = Vec::new();
    for (i, &s) in slots.iter().enumerate() { if s >= 0 && s as usize == f.len() { f.push(i); } }
    f
}
fn tally(u: &[i64], c: &[i64], s: usize) -> String {
    let (u, c) = (&u[s * 7..s * 7 + 7], &c[s * 4..s * 4 + 4]);
    format!("{}/{}/{}/{}/{}/{}/{}", u[0], u[1], u[2], u[3], u[4], opt(c[0], c[1]), opt(c[2], c[3]))
}

// usageExecutions on one lane: the executions in TS order (priors first, then the flagged attempt / item)
macro_rules! execs {
    ($m:ident, $d:expr) => {{
        let d: &Del = $d;
        let col = |f: &dyn Fn(&Att) -> i64| -> Vec<i64> { d.atts.iter().map(f).collect() };
        let flags = $m::executions_of(d.mode, d.status, &col(&|a| a.status), &col(&|a| a.started), &col(&|a| a.own.usage),
            &col(&|a| a.own.has_cost), &col(&|a| a.models));
        let flags = flags.ints();
        let mut out: Vec<&Ex> = Vec::new();
        if d.mode == WRITE {
            for (k, a) in d.atts.iter().enumerate() {
                out.extend(a.priors.iter());
                if flags[k] != 0 { out.push(&a.own); }
            }
        } else if flags.len() == 1 {
            out.extend(d.priors.iter());
            if flags[0] != 0 { out.push(&d.own); }
        }
        out
    }};
}

// addUsage columns over executions on one slot column: [usage 7 per slot], [cost 4 per slot]
macro_rules! sums {
    ($m:ident, $xs:expr, $slots:expr, $n:expr, $cw:expr) => {{
        let xs: &[&Ex] = $xs;
        let c = |f: &dyn Fn(&Ex) -> i64| -> Vec<i64> { xs.iter().map(|x| f(x)).collect() };
        let zero = vec![0i64; xs.len()];
        let one = vec![1i64; xs.len()];
        let (hcw, cw) = if $cw { (c(&|x| x.has_cw), c(&|x| x.cw)) } else { (zero.clone(), zero.clone()) };
        let u = $m::usage_sum($slots, $n, &zero, &one, &c(&|x| x.usage), &c(&|x| x.input), &c(&|x| x.cached),
            &c(&|x| x.output), &hcw, &cw);
        let k = $m::cost_sum($slots, $n, &zero, &c(&|x| x.has_cost), &c(&|x| x.micros), &c(&|x| x.has_cost), &one);
        (u.ints().to_vec(), k.ints().to_vec())
    }};
}

// one grouping of the delegation executions (engine / role / account map of usageOf)
macro_rules! group {
    ($m:ident, $xs:expr, $codes:expr, $texts:expr, $label:expr) => {{
        let xs: &[&Ex] = $xs;
        let present: Vec<i64> = xs.iter().map(|x| x.has_engine).collect();
        let texts: Vec<String> = $texts;
        let slots = $m::group_slots(&present, &$codes, &texts);
        let slots = slots.ints().to_vec();
        let f = first_of(&slots);
        if f.is_empty() { "_".to_string() } else {
            let (u, k) = sums!($m, xs, &slots, f.len() as i64, false);
            f.iter().enumerate().map(|(s, &i)| format!("{}/{}", $label(i), tally(&u, &k, s))).collect::<Vec<_>>().join(";")
        }
    }};
}

// One case on one lane. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "T" => {
                let d = parse_del(&mut t);
                if !$m::has_total(d.mode) { "none".to_string() } else {
                    let xs = execs!($m, &d);
                    let slots = vec![0i64; xs.len()];
                    let (u, k) = sums!($m, &xs, &slots, 1, true);
                    format!("{}/{}/{}/{}/{}/{}/{}/{}", u[0], u[1], u[2], u[3], u[4], opt(u[5], u[6]), opt(k[0], k[1]), opt(k[2], k[3]))
                }
            }
            "R" => {
                let x = parse_turn(&mut t);
                if !$m::row_of(x.copied != 0, x.imported != 0, x.has_engine != 0, x.pending != 0, x.app_exit != 0, x.status) {
                    "none".to_string()
                } else {
                    format!("{}/1/{}/{}/{}/{}/{}/{}", ENGINES[x.engine as usize], x.usage, x.input, x.cached, x.output,
                        opt(x.has_cost, x.micros), opt(x.has_cost, 1))
                }
            }
            "U" => {
                // engines: canceledUsage start rows (reset) then the counted turns
                let nc = t.int();
                let mut rows: Vec<[i64; 11]> = Vec::new(); // present, reset, engine, count, known, in, cached, out, has_cost, micros, has_ck / ck
                let mut ck: Vec<i64> = Vec::new();
                for _ in 0..nc {
                    let v: Vec<i64> = (0..10).map(|_| t.int()).collect();
                    rows.push([1, 1, v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8]]);
                    ck.push(v[9]);
                }
                let nt = t.int();
                for _ in 0..nt {
                    let x = parse_turn(&mut t);
                    let p = $m::row_of(x.copied != 0, x.imported != 0, x.has_engine != 0, x.pending != 0, x.app_exit != 0, x.status);
                    rows.push([p as i64, 0, x.engine, 1, x.usage, x.input, x.cached, x.output, x.has_cost, x.micros, x.has_cost]);
                    ck.push(1);
                }
                let c = |j: usize| -> Vec<i64> { rows.iter().map(|r| r[j]).collect() };
                let empty: Vec<String> = vec![String::new(); rows.len()];
                let slots = $m::group_slots(&c(0), &c(2), &empty);
                let slots = slots.ints().to_vec();
                let f = first_of(&slots);
                let zero = vec![0i64; rows.len()];
                let u = $m::usage_sum(&slots, f.len() as i64, &c(1), &c(3), &c(4), &c(5), &c(6), &c(7), &zero, &zero);
                let k = $m::cost_sum(&slots, f.len() as i64, &c(1), &c(8), &c(9), &c(10), &ck);
                let (u, k) = (u.ints().to_vec(), k.ints().to_vec());
                let engines = f.iter().enumerate().map(|(s, &i)| format!("{}/{}", ENGINES[rows[i][2] as usize], tally(&u, &k, s)))
                    .collect::<Vec<_>>().join(";");
                // delegations
                let nd = t.int();
                let ds: Vec<Del> = (0..nd).map(|_| parse_del(&mut t)).collect();
                let mut xs: Vec<&Ex> = Vec::new();
                let mut roles: Vec<i64> = Vec::new();
                for d in ds.iter() {
                    let e = execs!($m, d);
                    roles.extend(e.iter().map(|_| d.role));
                    xs.extend(e);
                }
                let ecodes: Vec<i64> = xs.iter().map(|x| x.engine).collect();
                let by_engine = group!($m, &xs, ecodes, vec![String::new(); xs.len()], |i: usize| ENGINES[xs[i].engine as usize].to_string());
                let by_role = group!($m, &xs, roles, vec![String::new(); xs.len()], |i: usize| ROLES[roles[i] as usize].to_string());
                let by_acc = group!($m, &xs, ecodes, xs.iter().map(|x| x.acc.clone()).collect(), |i: usize| {
                    let x = xs[i];
                    format!("{}/{}", ENGINES[x.engine as usize], if x.has_acc != 0 { format!("x{}.x{}", hex(&x.acc), hex(&x.name)) } else { "-".into() })
                });
                // compactions
                let nk = t.int();
                let ks: Vec<Vec<i64>> = (0..nk).map(|_| (0..10).map(|_| t.int()).collect()).collect();
                let kc = |j: usize| -> Vec<i64> { ks.iter().map(|r| r[j]).collect() };
                let made = $m::summaries_of(&kc(0), &kc(1), &kc(2), &kc(3));
                let sslots: Vec<i64> = made.ints().iter().map(|&f| if f != 0 { 0 } else { -1 }).collect();
                let summaries = if sslots.iter().all(|&s| s < 0) { "_".to_string() } else {
                    let zero = vec![0i64; ks.len()];
                    let one = vec![1i64; ks.len()];
                    let u = $m::usage_sum(&sslots, 1, &zero, &one, &kc(4), &kc(5), &kc(6), &kc(7), &zero, &zero);
                    let k = $m::cost_sum(&sslots, 1, &zero, &kc(8), &kc(9), &kc(8), &one);
                    tally(u.ints(), k.ints(), 0) // slot count = the made count
                };
                let compactions = $m::compactions_of(&kc(0), &kc(1));
                format!("{engines}|{compactions}|{by_engine}|{by_role}|{by_acc}|{summaries}")
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
struct Rng(u64);
impl Rng { fn next(&mut self, n: u64) -> i64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((self.0 >> 33) % n) as i64 } }

const NSLOTS: i64 = 8;
// usage / cost rows: slot (-1 for 1 in 16), reset (1 in 64), then the value columns
struct Rows { slots: Vec<i64>, reset: Vec<i64>, v: [Vec<i64>; 8] }
fn rows_input(n: usize, seed: u64) -> Rows {
    let mut r = Rng(seed);
    let mut x = Rows { slots: vec![], reset: vec![], v: Default::default() };
    for _ in 0..n {
        x.slots.push(if r.next(16) == 0 { -1 } else { r.next(NSLOTS as u64) });
        x.reset.push((r.next(64) == 0) as i64);
        x.v[0].push(1); x.v[1].push(r.next(2)); x.v[2].push(r.next(200000)); x.v[3].push(r.next(100000));
        x.v[4].push(r.next(50000)); x.v[5].push(r.next(2)); x.v[6].push(r.next(30000)); x.v[7].push(r.next(50000000));
    }
    x
}
// group rows: sessions of `per` executions, engine codes 0..5, account texts from 4 ids, 1 in 10 without an engine
struct Groups { present: Vec<Vec<i64>>, codes: Vec<Vec<i64>>, texts: Vec<Vec<String>> }
fn groups_input(sessions: usize, per: usize, seed: u64) -> Groups {
    let mut r = Rng(seed);
    let ids = ["acc_1", "acc_2", "", "é계정"];
    let mut g = Groups { present: vec![], codes: vec![], texts: vec![] };
    for _ in 0..sessions {
        g.present.push((0..per).map(|_| (r.next(10) != 0) as i64).collect());
        g.codes.push((0..per).map(|_| r.next(5)).collect());
        g.texts.push((0..per).map(|_| ids[r.next(4) as usize].to_string()).collect());
    }
    g
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $tag:literal, $rows:expr, $groups:expr) => {{
        let x: &'static Rows = $rows;
        let g: &'static Groups = $groups;
        let v: Vec<(String, String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("usage_sum_{}", $tag), "100000".into(), 10, Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..10 {
                    let u = $m::usage_sum(black_box(&x.slots), NSLOTS, &x.reset, &x.v[0], &x.v[1], &x.v[2], &x.v[3], &x.v[4], &x.v[5], &x.v[6]);
                    sum = sum.wrapping_add(u.ints().iter().map(|&q| q as u64).sum::<u64>());
                }
                sum
            })),
            (format!("cost_sum_{}", $tag), "100000".into(), 10, Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..10 {
                    let k = $m::cost_sum(black_box(&x.slots), NSLOTS, &x.reset, &x.v[5], &x.v[7], &x.v[1], &x.v[0]);
                    sum = sum.wrapping_add(k.ints().iter().map(|&q| q as u64).sum::<u64>());
                }
                sum
            })),
            (format!("group_slots_{}", $tag), "1000x200".into(), 1000, Box::new(move || {
                let mut sum = 0u64;
                for s in 0..g.codes.len() {
                    let o = $m::group_slots(black_box(&g.present[s]), &g.codes[s], &g.texts[s]);
                    sum += o.ints().iter().map(|&q| (q + 1) as u64).sum::<u64>();
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize) {
    let rows: &'static Rows = Box::leak(Box::new(rows_input(100000, 7)));
    let groups: &'static Groups = Box::leak(Box::new(groups_input(1000, 200, 11)));
    let all: Vec<_> = lanes!(hand, "hand", rows, groups).into_iter().zip(lanes!(sol, "pruv", rows, groups))
        .flat_map(|(h, p)| [h, p]).collect();
    for (name, n, calls, f) in all.iter() {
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
        println!("{{\"lane\":\"{name}\",\"n\":\"{n}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / *calls as f64);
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
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
