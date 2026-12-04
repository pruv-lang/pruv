#![allow(dead_code, unused_imports)]
// LMAP-CY harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <turns> <delegations> <calls>`
// times both lanes on the `undelivered` and `child_quiet` cells, hand and Pruv alternating round by round. The compiled
// Pruv module and the hand Rust are the two `#[path]` mods. Pruv takes an `Option<String>` param as `&Option<String>`,
// the hand as `Option<&str>`, so the lane macro takes the adapter. `&Vec<String>` passes as both `&Vec` and `&[String]`.
// Line formats (run.py writes them; a list is `,`-joined or `~` when empty, texts hex UTF-8 with `-` the empty text,
// an option `~` for None):
//   C
//   A <on> <temporary> <settings assistant> <run as> <engine code> <codex reach>
//   P <status> <restart notice> <canceled> <delivered> <corrected> <correction delivered> <in flight> <turn status>
//   W <t_id> <t_status> <t_no_parent> <t_from_via> <t_from_session> <t_from_chain> <s_turn> <s_status> <s_off> <s_ids>
//     <d_id> <d_turn> <d_status> <d_restart_notice> <d_canceled> <d_delivered> <d_corrected> <d_correction_delivered>
//     <c_id> <c_delivered> <c_dropped> <parent> <q_no_parent> <q_continuation> <q_off> <q_ids> <spec no parent>
//     <spec parent report> <spec recovery> <spec auto continue> <from via> <from session> <from chain> <ids>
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
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn h_opt(o: &Option<String>) -> Option<&str> { o.as_deref() }
fn s_opt(o: &Option<String>) -> &Option<String> { o }
fn bit(x: bool) -> char { if x { '1' } else { '0' } }

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn items(&mut self) -> Vec<&'a str> { let x = self.next(); if x == "~" { Vec::new() } else { x.split(',').collect() } }
    fn strs(&mut self) -> Vec<String> { self.items().into_iter().map(unhex).collect() }
    fn ints(&mut self) -> Vec<i64> { self.items().into_iter().map(|x| x.parse().unwrap()).collect() }
    fn bools(&mut self) -> Vec<bool> { self.items().into_iter().map(|x| x == "1").collect() }
    fn opt(&mut self) -> Option<String> { let x = self.next(); if x == "~" { None } else { Some(unhex(x)) } }
}

// one session world, the columns the host flattens once per call
struct World {
    t_id: Vec<String>, t_status: Vec<i64>, t_np: Vec<bool>, t_via: Vec<i64>, t_sess: Vec<String>, t_chain: Vec<String>,
    s_turn: Vec<i64>, s_status: Vec<i64>, s_off: Vec<i64>, s_ids: Vec<String>,
    d_id: Vec<String>, d_turn: Vec<String>, d_status: Vec<i64>, d_rn: Vec<bool>, d_can: Vec<bool>, d_del: Vec<bool>,
    d_cor: Vec<bool>, d_cdel: Vec<bool>,
    c_id: Vec<String>, c_del: Vec<bool>, c_drop: Vec<bool>,
    parent: Option<String>, q_np: Vec<bool>, q_cont: Vec<bool>, q_off: Vec<i64>, q_ids: Vec<String>,
    spec_np: bool, spec_pr: bool, spec_rec: bool, spec_ac: bool, f_via: i64, f_sess: Option<String>, f_chain: Option<String>,
    ids: Vec<String>,
}
fn world(t: &mut Toks) -> World {
    World {
        t_id: t.strs(), t_status: t.ints(), t_np: t.bools(), t_via: t.ints(), t_sess: t.strs(), t_chain: t.strs(),
        s_turn: t.ints(), s_status: t.ints(), s_off: t.ints(), s_ids: t.strs(),
        d_id: t.strs(), d_turn: t.strs(), d_status: t.ints(), d_rn: t.bools(), d_can: t.bools(), d_del: t.bools(),
        d_cor: t.bools(), d_cdel: t.bools(),
        c_id: t.strs(), c_del: t.bools(), c_drop: t.bools(),
        parent: t.opt(), q_np: t.bools(), q_cont: t.bools(), q_off: t.ints(), q_ids: t.strs(),
        spec_np: t.flag(), spec_pr: t.flag(), spec_rec: t.flag(), spec_ac: t.flag(), f_via: t.int(), f_sess: t.opt(),
        f_chain: t.opt(), ids: t.strs(),
    }
}

macro_rules! undelivered {
    ($m:ident, $w:expr, $id:expr) => {
        $m::undelivered(&$w.c_id, &$w.c_del, &$w.c_drop, &$w.d_id, &$w.d_status, &$w.d_rn, &$w.d_can, &$w.d_del, &$w.d_cor,
                        &$w.d_cdel, &$w.t_status, &$w.s_turn, &$w.s_status, &$w.s_off, &$w.s_ids, $id)
    };
}
macro_rules! child_quiet {
    ($m:ident, $o:ident, $w:expr) => {
        $m::child_quiet($o(&$w.parent), &$w.t_id, &$w.t_np, &$w.t_via, &$w.t_sess, &$w.t_chain, &$w.d_id, &$w.d_turn,
                        $w.spec_pr, $w.spec_rec, $w.spec_ac, &$w.q_cont, &$w.q_off, &$w.q_ids, $w.f_via, $o(&$w.f_sess),
                        $o(&$w.f_chain))
    };
}

// One case on one lane (`$m` the module, `$o` its Option<String> adapter). Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $o:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "C" => (0..$m::acp_engine_count()).map(|k| $m::acp_engine_id(k).to_string()).collect::<Vec<_>>().join(","),
            "A" => {
                let (on, tmp, sa, ra) = (t.flag(), t.flag(), t.flag(), t.flag());
                let engine = t.int();
                let reach = t.flag();
                let mut s = String::new();
                s.push(bit($m::app_action_tools_on(on, tmp, sa, ra, engine)));
                s.push(bit($m::can_read_more_on(on, tmp, sa, ra, engine, reach)));
                s.push(bit($m::is_acp_engine(engine)));
                s
            }
            "P" => {
                let status = t.int();
                let (rn, can, del, cor, cdel, fl) = (t.flag(), t.flag(), t.flag(), t.flag(), t.flag(), t.flag());
                let ts = t.int();
                let mut s = String::new();
                s.push(bit($m::delivery_pending(can, del, cor, cdel)));
                s.push(bit($m::delegation_undelivered(status, rn, can, del, cor, cdel, fl)));
                s.push(bit($m::steer_live(ts)));
                s
            }
            "W" => {
                let w = world(&mut t);
                let mut s = String::new();
                s.push(bit($m::quiet_start(&w.t_id, &w.t_np, &w.d_id, &w.d_turn, w.spec_np, &w.q_np, &w.q_off, &w.q_ids)));
                s.push(bit(child_quiet!($m, $o, w)));
                s.push(bit($m::from_parent($o(&w.parent), &w.t_via, &w.t_sess, &w.t_chain, w.f_via, $o(&w.f_sess), $o(&w.f_chain))));
                s.push(bit($m::clears_on_steer($o(&w.parent), &w.t_via, &w.t_sess, &w.t_chain, w.f_via, $o(&w.f_sess), $o(&w.f_chain))));
                s.push('|');
                for id in w.ids.iter() { s.push(bit(undelivered!($m, w, id))); }
                s.push('|');
                for id in w.ids.iter() {
                    s.push(bit($m::in_flight_delivery(&w.t_status, &w.s_turn, &w.s_status, &w.s_off, &w.s_ids, id)));
                }
                s
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// UUID-shaped ids from a fixed LCG
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); self.0 >> 11 }
    fn uuid(&mut self) -> String {
        let (a, b, c) = (self.next(), self.next(), self.next());
        format!("{:08x}-{:04x}-4{:03x}-a{:03x}-{:012x}", a as u32, (b & 0xffff) as u16, (b >> 16) & 0xfff, (b >> 28) & 0xfff,
                c & 0xffff_ffff_ffff)
    }
}

// n turns (every 5th live with one sending steer carrying two delegation ids, every 3rd noParentReport, every 7th sent by
// the parent AI), d delegations (owning turn (k * 7) % n; completed, every 9th running, every 4th delivered), d / 4 child
// results (every 3rd delivered); parent set; a 3-item queue, each delivering 2 delegation ids; origin local.
// Query ids: delegations, children and unknown UUIDs in turn.
fn perf_world(n: usize, d: usize) -> World {
    let mut r = Lcg(7);
    let parent = r.uuid();
    let t_id: Vec<String> = (0..n).map(|_| r.uuid()).collect();
    let d_id: Vec<String> = (0..d).map(|_| r.uuid()).collect();
    let nc = (d / 4).max(1);
    let c_id: Vec<String> = (0..nc).map(|_| r.uuid()).collect();
    let chains: Vec<String> = (0..n).map(|_| r.uuid()).collect();
    let (mut s_turn, mut s_status, mut s_off, mut s_ids) = (Vec::new(), Vec::new(), vec![0i64], Vec::new());
    for k in (0..n).step_by(5) {
        s_turn.push(k as i64);
        s_status.push(0);
        s_ids.push(d_id[(k * 3) % d].clone());
        s_ids.push(d_id[(k * 3 + 1) % d].clone());
        s_off.push(s_ids.len() as i64);
    }
    let mut q_ids = Vec::new();
    for j in 0..6 { q_ids.push(d_id[(d / 2 + j * 37) % d].clone()); }
    let mut ids = Vec::new();
    for k in 0..64 {
        ids.push(match k % 4 { 0 | 1 => d_id[(k * 13) % d].clone(), 2 => c_id[k % nc].clone(), _ => r.uuid() });
    }
    World {
        t_status: (0..n).map(|k| if k % 5 == 0 { 0 } else { 3 }).collect(),
        t_np: (0..n).map(|k| k % 3 == 0).collect(),
        t_via: (0..n).map(|k| if k % 7 == 0 { 2 } else { 0 }).collect(),
        t_sess: (0..n).map(|k| if k % 7 == 0 { parent.clone() } else { String::new() }).collect(),
        t_chain: (0..n).map(|k| if k % 7 == 0 { chains[k].clone() } else { String::new() }).collect(),
        d_turn: (0..d).map(|k| t_id[(k * 7) % n].clone()).collect(),
        d_status: (0..d).map(|k| if k % 9 == 0 { 0 } else { 1 }).collect(),
        d_rn: vec![false; d], d_can: vec![false; d], d_del: (0..d).map(|k| k % 4 == 0).collect(), d_cor: vec![false; d],
        d_cdel: vec![false; d],
        c_del: (0..nc).map(|k| k % 3 == 0).collect(), c_drop: vec![false; nc],
        t_id, s_turn, s_status, s_off, s_ids, d_id, c_id,
        parent: Some(parent), q_np: vec![false; 3], q_cont: vec![false; 3], q_off: vec![0, 2, 4, 6], q_ids,
        spec_np: false, spec_pr: false, spec_rec: false, spec_ac: false, f_via: 0, f_sess: None, f_chain: None, ids,
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lane {
    ($m:ident, $o:ident, $kind:expr, $w:expr, $calls:expr) => {{
        let w: &'static World = $w;
        let calls: usize = $calls;
        let f: Box<dyn Fn() -> u64> = if $kind == "undelivered" {
            Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls { sum += undelivered!($m, w, black_box(w.ids[k % w.ids.len()].as_str())) as u64; }
                sum
            })
        } else {
            Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..calls { sum += child_quiet!($m, $o, black_box(w)) as u64; }
                sum
            })
        };
        f
    }};
}

fn perf(rounds: usize, n: usize, d: usize, calls: usize) {
    let w: &'static World = Box::leak(Box::new(perf_world(n, d)));
    for kind in ["undelivered", "child_quiet"] {
        let lanes = [lane!(hand, h_opt, kind, w, calls), lane!(sol, s_opt, kind, w, calls)];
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
            println!("{{\"lane\":\"{kind}_{tag}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{},\"check\":{}}}",
                m as f64 / calls as f64, allocs[k] / rounds as u64, sums[k]);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, h_opt, line), case!(sol, s_opt, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap(), args[5].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <turns> <delegations> <calls>"),
    }
}
