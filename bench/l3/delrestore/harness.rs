#![allow(dead_code, unused_imports, unused_mut)]
// LMAP-EE harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes on notice_groups
// (M 1,000 / L 100,000 delegations) and last_attempt_run (L 10,000 runs) over seeded inputs.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. The `Vec<i64>` results are a `Vec` on rs/rust
// and a `PruvOwned<i64>` on rs/llvm, so run.py fills the OUTIMPL slot with the llvm impl.
// `boot!` is the host glue of recoverDelegationsAtBoot (README "Host"): it walks the records in the TS order and writes the
// fields from what the entries return; the same glue runs on both lanes, only the entries differ.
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
    fn text(&mut self) -> String { unhex(self.next()) }
    fn opt_text(&mut self) -> Option<String> { let set = self.int() != 0; let raw = unhex(self.next()); if set { Some(raw) } else { None } }
    fn ints(&mut self) -> Vec<i64> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(|v| v.parse().unwrap()).collect() } }
    fn texts(&mut self) -> Vec<String> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(unhex).collect() } }
}

const STATUS: [&str; 9] = ["running", "completed", "failed", "timeout", "stopped", "interrupted", "unknown", "preparing", "weird"];
const STAGE: [&str; 6] = ["preparing", "writing", "done", "partial", "failed", "interrupted"];
const END: [&str; 7] = ["ok", "failed", "timeout", "stopped", "interrupted", "unknown", "reap-failed"];
const RUNNING: i64 = 0;
const FAILED: i64 = 2;
const INTERRUPTED: i64 = 5;
const UNKNOWN: i64 = 6;
const WRITE: i64 = 1;
const COMMAND: i64 = 2;

// One delegation record as host fields (run.py item_tokens order).
#[derive(Clone)]
struct It {
    id: String, status: i64, mode: i64, delivered: i64, rq: i64, rn: i64, intr: i64, corrected: i64, cd: i64,
    ma_state: i64, ma_by: i64, rf: [i64; 6], stop: i64, reaped: i64, code: i64, has_code: i64, has_signal: i64,
    ferr: Option<String>, has_i18n: i64, pid_present: i64, pid_gone: i64, item_stop: i64,
    run_att: Vec<String>, run_end: Vec<i64>, has_write: i64, op_ids: Vec<String>, op_stage: Vec<i64>,
    att_ids: Vec<String>, att_status: Vec<i64>,
}
fn parse_it(t: &mut Toks) -> It {
    It {
        id: t.text(), status: t.int(), mode: t.int(), delivered: t.int(), rq: t.int(), rn: t.int(), intr: t.int(),
        corrected: t.int(), cd: t.int(), ma_state: t.int(), ma_by: t.int(),
        rf: [t.int(), t.int(), t.int(), t.int(), t.int(), t.int()], stop: t.int(), reaped: t.int(), code: t.int(),
        has_code: t.int(), has_signal: t.int(), ferr: t.opt_text(), has_i18n: t.int(), pid_present: t.int(),
        pid_gone: t.int(), item_stop: t.int(), run_att: t.texts(), run_end: t.ints(), has_write: t.int(),
        op_ids: t.texts(), op_stage: t.ints(), att_ids: t.texts(), att_status: t.ints(),
    }
}
fn parse_b(t: &mut Toks) -> Vec<It> { let n = t.int(); (0..n).map(|_| parse_it(t)).collect() }

fn col(v: &[It], f: impl Fn(&It) -> i64) -> Vec<i64> { v.iter().map(f).collect() }
fn dots(v: Vec<String>) -> String { if v.is_empty() { "_".into() } else { v.join(".") } }

// recoverDelegationsAtBoot on one lane: `touched|holds|writes|items` (judge.mjs encoding)
macro_rules! boot {
    ($m:ident, $items:expr) => {{
        let mut d: Vec<It> = $items.clone();
        let n = d.len();
        let mut reason = vec![0i64; n];
        let mut process = vec![0i64; n];
        let mut err = vec![0i64; n];
        let mut ofe: Vec<Option<(i64, bool)>> = vec![None; n];
        let stale = $m::stale(&col(&d, |x| x.status), &col(&d, |x| x.mode));
        let stale = stale.ints().to_vec();
        let mut touched = false;
        for i in 0..n {
            if stale[i] == 0 { continue; }
            touched = true;
            let x = &mut d[i];
            let packed = if x.mode == COMMAND {
                let has = $m::result_usable(x.rf[0], x.rf[1], x.rf[2], x.rf[3], x.rf[4], x.rf[5]);
                let p = $m::command_end(has as i64, x.pid_present, x.pid_gone, x.stop, x.reaped, x.item_stop, x.code);
                if has {
                    if let Some(raw) = &x.ferr {
                        let c = $m::error_cut(raw, 1000);
                        ofe[i] = Some((c, x.has_i18n != 0 && c == raw.len() as i64));
                    }
                    let s = p & 7;
                    if s != INTERRUPTED && s != UNKNOWN {
                        err[i] = $m::end_error_parts((s == FAILED) as i64, x.has_code, x.has_signal, x.reaped);
                    }
                }
                p
            } else {
                $m::worker_unknown(x.pid_present, x.pid_gone)
            };
            x.status = packed & 7;
            if (packed >> 3) & 1 != 0 { x.intr = 1; }
            reason[i] = (packed >> 4) & 15;
            process[i] = (packed >> 8) & 3;
            let k = x.run_end.len();
            let e = $m::close_last_run(x.status, (k > 0) as i64, if k > 0 { (x.run_end[k - 1] >= 0) as i64 } else { 0 });
            if e >= 0 { x.run_end[k - 1] = e; }
        }
        let cl = $m::clear_corrections(&col(&d, |x| x.status), &col(&d, |x| x.delivered), &col(&d, |x| x.corrected), &col(&d, |x| x.cd));
        for (i, &f) in cl.ints().iter().enumerate() {
            if f != 0 { d[i].corrected = 0; d[i].cd = 0; touched = true; }
        }
        let groups = $m::notice_groups(&col(&d, |x| x.status), &col(&d, |x| x.mode), &col(&d, |x| x.delivered),
            &col(&d, |x| x.rq), &col(&d, |x| x.rn), &col(&d, |x| x.intr), &stale);
        let groups = groups.ints().to_vec();
        for i in 0..n {
            if groups[i] < 0 { continue; }
            if d[i].status == INTERRUPTED || d[i].status == UNKNOWN { d[i].rn = 1; }
            d[i].rq = 1;
            touched = true;
        }
        let mut holds: Vec<String> = Vec::new();
        for gcode in 0..3 {
            let ids: Vec<String> = (0..n).filter(|&i| groups[i] == gcode).map(|i| d[i].id.clone()).collect();
            if !ids.is_empty() { holds.push(format!("{gcode}:{}", ids.join(","))); }
        }
        let corr = $m::correction_ids(&col(&d, |x| x.status), &col(&d, |x| x.mode), &col(&d, |x| x.delivered),
            &col(&d, |x| x.corrected), &col(&d, |x| x.cd), &groups);
        let corr = corr.ints().to_vec();
        let cids: Vec<String> = (0..n).filter(|&i| corr[i] != 0).map(|i| d[i].id.clone()).collect();
        if !cids.is_empty() {
            for i in 0..n { if corr[i] != 0 && d[i].status == INTERRUPTED { d[i].rn = 1; } }
            holds.push(format!("3:{}", cids.join(",")));
        }
        let ma = $m::clear_main_apply(&col(&d, |x| x.ma_state), &col(&d, |x| x.ma_by));
        for (i, &f) in ma.ints().iter().enumerate() {
            if f != 0 { d[i].ma_state = -1; touched = true; }
        }
        let mut writes: Vec<String> = Vec::new();
        for i in 0..n {
            let x = &mut d[i];
            if x.mode != WRITE || x.has_write == 0 { continue; }
            let ops = $m::interrupt_ops(&x.op_stage);
            let mut op_out: Vec<String> = Vec::new();
            for (k, &o) in ops.ints().iter().enumerate() {
                if o >= 0 { op_out.push(format!("{}~{o}", x.op_ids[k])); x.op_stage[k] = 5; touched = true; }
            }
            let live = $m::live_attempts(x.status, &x.att_status);
            let mut att_out: Vec<String> = Vec::new();
            for (k, &f) in live.ints().iter().enumerate() {
                if f == 0 { continue; }
                x.att_status[k] = INTERRUPTED;
                touched = true;
                let r = $m::last_attempt_run(&x.run_att, &x.att_ids[k]);
                if r >= 0 && x.run_end[r as usize] < 0 { x.run_end[r as usize] = $m::run_end_of(INTERRUPTED); }
                att_out.push(x.att_ids[k].clone());
            }
            if op_out.is_empty() && att_out.is_empty() { continue; }
            writes.push(format!("{}:{}:{}", x.id, att_out.join(","), op_out.join(",")));
        }
        let items: Vec<String> = (0..n).map(|i| {
            let x = &d[i];
            let f = match ofe[i] { None => "-".to_string(), Some((c, k)) => format!("{c}.{}", k as i64) };
            let w = x.mode == WRITE && x.has_write != 0;
            format!("{}/{}/{}/{}/{}{}/{}{}/{}/{}/{}/{}/{}/{}", STATUS[x.status as usize], x.intr, reason[i], process[i], x.rn, x.rq,
                x.corrected, x.cd, (x.ma_state >= 0) as i64, err[i], f,
                dots(x.run_end.iter().map(|&e| if e < 0 { "-".to_string() } else { END[e as usize].to_string() }).collect()),
                dots(if w { x.op_stage.iter().map(|&s| STAGE[s as usize].to_string()).collect() } else { vec![] }),
                dots(if w { x.att_status.iter().map(|&s| STATUS[s as usize].to_string()).collect() } else { vec![] }))
        }).collect();
        let l = |v: Vec<String>| if v.is_empty() { "_".to_string() } else { v.join(";") };
        format!("{}|{}|{}|{}", touched as i64, l(holds), l(writes), items.join(" "))
    }};
}

// One case on one lane. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "A" => ($m::attempt_live(t.int()) as i64).to_string(),
            "E" => {
                let raw = t.text();
                let i18n = t.int() != 0;
                let c = $m::error_cut(&raw, 1000);
                format!("{c}.{}", (i18n && c == raw.len() as i64) as i64)
            }
            "C" => {
                let raw = t.text();
                if raw.is_empty() { "-1".to_string() } else { $m::error_cut(&raw, 4000).to_string() }
            }
            "L" => {
                let runs = t.texts();
                let id = t.text();
                $m::last_attempt_run(&runs, &id).to_string()
            }
            "B" => { let items = parse_b(&mut t); boot!($m, &items) }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
struct Rng(u64);
impl Rng { fn next(&mut self, n: u64) -> i64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((self.0 >> 33) % n) as i64 } }

struct Notice { v: [Vec<i64>; 7] }
fn notice_input(n: usize, seed: u64) -> Notice {
    let mut r = Rng(seed);
    let mut v: [Vec<i64>; 7] = Default::default();
    for _ in 0..n {
        v[0].push(r.next(7)); v[1].push(r.next(3)); v[2].push((r.next(3) == 0) as i64); v[3].push((r.next(5) == 0) as i64);
        v[4].push(r.next(2)); v[5].push(r.next(2)); v[6].push(r.next(2));
    }
    Notice { v }
}
fn runs_input(n: usize, seed: u64) -> (Vec<String>, Vec<String>) {
    let mut r = Rng(seed);
    let ids: Vec<String> = (0..n).map(|_| format!("att-{}", r.next(64))).collect();
    // probes: present ids (found from the back) and absent ones (a full walk)
    let probes: Vec<String> = (0..16).map(|k| if k % 4 == 0 { "absent".to_string() } else { format!("att-{}", r.next(64)) }).collect();
    (ids, probes)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $tag:literal, $nm:expr, $nl:expr, $runs:expr) => {{
        let nm: &'static Notice = $nm;
        let nl: &'static Notice = $nl;
        let runs: &'static (Vec<String>, Vec<String>) = $runs;
        let ng = |x: &'static Notice, calls: usize| -> Box<dyn Fn() -> u64> {
            Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..calls {
                    let v = &x.v;
                    let g = $m::notice_groups(black_box(&v[0]), &v[1], &v[2], &v[3], &v[4], &v[5], &v[6]);
                    sum += g.ints().iter().map(|&q| (q + 1) as u64).sum::<u64>();
                }
                sum
            })
        };
        let v: Vec<(String, String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("notice_groups_{}", $tag), "1000".into(), 1000, ng(nm, 1000)),
            (format!("notice_groups_{}", $tag), "100000".into(), 10, ng(nl, 10)),
            (format!("last_attempt_run_{}", $tag), "10000".into(), 1600, Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..100 {
                    for p in runs.1.iter() { sum += ($m::last_attempt_run(black_box(&runs.0), p) + 1) as u64; }
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize) {
    let nm: &'static Notice = Box::leak(Box::new(notice_input(1000, 7)));
    let nl: &'static Notice = Box::leak(Box::new(notice_input(100000, 11)));
    let runs: &'static (Vec<String>, Vec<String>) = Box::leak(Box::new(runs_input(10000, 13)));
    let all: Vec<_> = lanes!(hand, "hand", nm, nl, runs).into_iter().zip(lanes!(sol, "pruv", nm, nl, runs))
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
