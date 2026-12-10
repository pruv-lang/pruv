#![allow(dead_code, unused_imports)]
// LMAP-YX harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <turns> <delegations> <calls>`
// times both lanes on the `undelivered` and `child_quiet` cells, hand and Pruv alternating round by round;
// `mem <hand|pruv> <kind> <turns> <delegations> <calls>` runs one lane alone for peak heap (and max RSS from outside).
// The compiled Pruv module and the hand Rust are the two `#[path]` mods; `lane!` writes the same code over each. Pruv
// takes `Option<String>` / `Option<SentFrom>` params as `&Option<..>`, the hand as `Option<&..>`, so each lane brings
// its two adapters.
// Line formats (run.py writes them; texts are hex UTF-8 with `-` the empty text, `~` is None, a list is `,`-joined or
// `~` when empty; enums are numbers in the declaration order of root.pruv):
//   C
//   A <on> <temporary> <settings assistant> <run as> <engine | ~> <mode text | ~> <codex reach>
//   P <status> <restart notice> <canceled> <delivered> <corrected> <correction delivered> <in flight> <turn status>
//   W <n> {<id> <status> <no parent> <from> <n> {<steer status> <delivery list>}}   turns
//     <n> {<id> <turn id> <status> <restart notice> <canceled> <delivered> <corrected> <correction delivered>}
//     <n> {<id> <delivered> <dropped>}   child results
//     <parent | ~> <n> {<no parent> <parent report> <continuation> <delivery list>}   queue
//     <spec no parent> <spec parent report> <spec recovery> <spec auto continue> <from> <ids list>
//   <from> = `~` | <via> <session | ~> <chain | ~>
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let now = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(now, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn bit(x: bool) -> char { if x { '1' } else { '0' } }

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> usize { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn strs(&mut self) -> Vec<String> { let x = self.next(); if x == "~" { Vec::new() } else { x.split(',').map(unhex).collect() } }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn opt(&mut self) -> Option<String> { let x = self.next(); if x == "~" { None } else { Some(unhex(x)) } }
}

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

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lane {
    ($name:ident, $m:ident, $($adapters:item)*) => {
        mod $name {
            use super::*;
            use super::$m as m;
            $($adapters)*

            const ENGINES: [m::Engine; 10] = [m::Engine::Codex, m::Engine::Claude, m::Engine::Agy, m::Engine::Grok,
                m::Engine::Opencode, m::Engine::Kiro, m::Engine::Qwen, m::Engine::Gemini, m::Engine::Copilot, m::Engine::Cursor];
            fn turn_status(k: usize) -> m::TurnStatus {
                [m::TurnStatus::Running, m::TurnStatus::WaitingApproval, m::TurnStatus::Stopping, m::TurnStatus::Other][k]
            }
            fn del_status(k: usize) -> m::DelegationStatus {
                [m::DelegationStatus::Running, m::DelegationStatus::Interrupted, m::DelegationStatus::Other][k]
            }
            fn sent_from(t: &mut Toks) -> Option<m::SentFrom> {
                let x = t.next();
                if x == "~" { return None; }
                let via = [m::Via::Ai, m::Via::Other][x.parse::<usize>().unwrap()];
                Some(m::SentFrom { via, session_id: t.opt(), chain_id: t.opt() })
            }
            fn delegation(t: &mut Toks) -> m::Delegation {
                m::Delegation { id: t.text(), turn_id: t.text(), status: del_status(t.int()), restart_notice: t.flag(),
                    canceled: t.flag(), delivered: t.flag(), corrected: t.flag(), correction_delivered: t.flag() }
            }

            // one session world: the records the host builds once
            pub struct World {
                pub turns: Vec<m::Turn>,
                pub delegations: Vec<m::Delegation>,
                pub children: Vec<m::ChildResult>,
                pub parent: Option<String>,
                pub queue: Vec<m::Queued>,
                pub spec: m::Spec,
                pub from: Option<m::SentFrom>,
                pub ids: Vec<String>,
            }
            fn world(t: &mut Toks) -> World {
                let turns = (0..t.int()).map(|_| m::Turn {
                    id: t.text(), status: turn_status(t.int()), no_parent_report: t.flag(), sent_from: sent_from(t),
                    steers: (0..t.int()).map(|_| m::Steer {
                        status: [m::SteerStatus::Delivered, m::SteerStatus::Other][t.int()], delivery: t.strs() }).collect(),
                }).collect();
                let delegations = (0..t.int()).map(|_| delegation(t)).collect();
                let children = (0..t.int()).map(|_| m::ChildResult { id: t.text(), delivered: t.flag(), dropped: t.flag() }).collect();
                let parent = t.opt();
                let queue = (0..t.int()).map(|_| m::Queued {
                    no_parent_report: t.flag(), parent_report: t.flag(), continuation: t.flag(), delivery: t.strs() }).collect();
                let spec = m::Spec { no_parent_report: t.flag(), parent_report: t.flag(), recovery: t.flag(), auto_continue: t.flag() };
                let from = sent_from(t);
                World { turns, delegations, children, parent, queue, spec, from, ids: t.strs() }
            }

            fn child_quiet(w: &World) -> bool {
                m::child_quiet(text(&w.parent), &w.turns, &w.delegations, w.spec, &w.queue, from(&w.from))
            }
            fn undelivered(w: &World, id: &str) -> bool { m::undelivered(&w.children, &w.delegations, &w.turns, id) }

            // One case on this lane. Output forms as judge.mjs.
            pub fn case(line: &str) -> String {
                let mut t = Toks { t: line.split(' ').collect(), k: 0 };
                let mut s = String::new();
                match t.next() {
                    "C" => for e in ENGINES { s.push(bit(m::is_acp_engine(e))); },
                    "A" => {
                        let on = t.flag();
                        let owner = m::Owner { temporary: t.flag(), settings_assistant: t.flag(), run_as: t.flag() };
                        let x = t.next();
                        let engine = if x == "~" { None } else { Some(ENGINES[x.parse::<usize>().unwrap()]) };
                        let mode = t.opt();
                        let reach = t.flag();
                        s.push(bit(m::app_action_tools_on(on, owner, engine)));
                        s.push(bit(m::can_read_more_on(on, owner, engine, text(&mode), reach)));
                        s.push(bit(match engine { Some(e) => m::is_acp_engine(e), None => false }));
                        s.push(bit(m::codex_read_only(text(&mode))));
                    }
                    "P" => {
                        let status = del_status(t.int());
                        let item = m::Delegation { id: "d".to_string(), turn_id: "t".to_string(), status, restart_notice: t.flag(),
                            canceled: t.flag(), delivered: t.flag(), corrected: t.flag(), correction_delivered: t.flag() };
                        let in_flight = t.flag();
                        s.push(bit(m::delivery_pending(&item)));
                        s.push(bit(m::delegation_undelivered(&item, in_flight)));
                        s.push(bit(m::steer_live(turn_status(t.int()))));
                    }
                    "W" => {
                        let w = world(&mut t);
                        s.push(bit(m::quiet_start(&w.turns, &w.delegations, w.spec, &w.queue)));
                        s.push(bit(child_quiet(&w)));
                        s.push(bit(m::from_parent(text(&w.parent), &w.turns, from(&w.from))));
                        s.push(bit(m::clears_on_steer(text(&w.parent), &w.turns, from(&w.from))));
                        s.push('|');
                        for id in w.ids.iter() { s.push(bit(undelivered(&w, id))); }
                        s.push('|');
                        for id in w.ids.iter() { s.push(bit(m::in_flight_delivery(&w.turns, id))); }
                    }
                    p => panic!("bad case {p}"),
                }
                s
            }

            // n turns (every 5th live with one sending steer carrying two delegation ids, every 3rd noParentReport, every
            // 7th sent by the parent AI), d delegations (owning turn (k * 7) % n; completed, every 9th running, every 4th
            // delivered), d / 4 child results (every 3rd delivered); parent set; a 3-item queue, each delivering 2
            // delegation ids; origin local. Query ids: delegations, children and unknown UUIDs in turn.
            pub fn perf_world(n: usize, d: usize) -> World {
                let mut r = Lcg(7);
                let parent = r.uuid();
                let t_id: Vec<String> = (0..n).map(|_| r.uuid()).collect();
                let d_id: Vec<String> = (0..d).map(|_| r.uuid()).collect();
                let nc = (d / 4).max(1);
                let c_id: Vec<String> = (0..nc).map(|_| r.uuid()).collect();
                let chains: Vec<String> = (0..n).map(|_| r.uuid()).collect();
                let turns = (0..n).map(|k| m::Turn {
                    id: t_id[k].clone(),
                    status: if k % 5 == 0 { m::TurnStatus::Running } else { m::TurnStatus::Other },
                    no_parent_report: k % 3 == 0,
                    sent_from: Some(if k % 7 == 0 {
                        m::SentFrom { via: m::Via::Ai, session_id: Some(parent.clone()), chain_id: Some(chains[k].clone()) }
                    } else {
                        m::SentFrom { via: m::Via::Other, session_id: None, chain_id: None }
                    }),
                    steers: if k % 5 == 0 {
                        vec![m::Steer { status: m::SteerStatus::Other, delivery: vec![d_id[(k * 3) % d].clone(), d_id[(k * 3 + 1) % d].clone()] }]
                    } else {
                        Vec::new()
                    },
                }).collect();
                let delegations = (0..d).map(|k| m::Delegation {
                    id: d_id[k].clone(), turn_id: t_id[(k * 7) % n].clone(),
                    status: if k % 9 == 0 { m::DelegationStatus::Running } else { m::DelegationStatus::Other },
                    restart_notice: false, canceled: false, delivered: k % 4 == 0, corrected: false, correction_delivered: false,
                }).collect();
                let children = (0..nc).map(|k| m::ChildResult { id: c_id[k].clone(), delivered: k % 3 == 0, dropped: false }).collect();
                let queue = (0..3).map(|q| m::Queued {
                    no_parent_report: false, parent_report: false, continuation: false,
                    delivery: (0..2).map(|j| d_id[(d / 2 + (q * 2 + j) * 37) % d].clone()).collect(),
                }).collect();
                let mut ids = Vec::new();
                for k in 0..64 {
                    ids.push(match k % 4 { 0 | 1 => d_id[(k * 13) % d].clone(), 2 => c_id[k % nc].clone(), _ => r.uuid() });
                }
                World {
                    turns, delegations, children, parent: Some(parent), queue,
                    spec: m::Spec { no_parent_report: false, parent_report: false, recovery: false, auto_continue: false },
                    from: Some(m::SentFrom { via: m::Via::Other, session_id: None, chain_id: None }), ids,
                }
            }

            pub fn run(kind: &str, w: &World, calls: usize) -> u64 {
                let mut sum = 0u64;
                if kind == "undelivered" {
                    for k in 0..calls { sum += undelivered(w, black_box(w.ids[k % w.ids.len()].as_str())) as u64; }
                } else {
                    for _ in 0..calls { sum += child_quiet(black_box(w)) as u64; }
                }
                sum
            }
        }
    };
}

lane!(lane_hand, hand,
    fn text(o: &Option<String>) -> Option<&str> { o.as_deref() }
    fn from(o: &Option<m::SentFrom>) -> Option<&m::SentFrom> { o.as_ref() }
);
lane!(lane_pruv, sol,
    fn text(o: &Option<String>) -> &Option<String> { o }
    fn from(o: &Option<m::SentFrom>) -> &Option<m::SentFrom> { o }
);

fn perf(rounds: usize, n: usize, d: usize, calls: usize) {
    let h = lane_hand::perf_world(n, d);
    let p = lane_pruv::perf_world(n, d);
    for kind in ["undelivered", "child_quiet"] {
        let lanes: [Box<dyn Fn() -> u64 + '_>; 2] =
            [Box::new(|| lane_hand::run(kind, &h, calls)), Box::new(|| lane_pruv::run(kind, &p, calls))];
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

// one lane alone: peak heap over world building and the calls
fn mem(lane: &str, kind: &str, n: usize, d: usize, calls: usize) {
    let (sum, allocs) = if lane == "hand" {
        let w = lane_hand::perf_world(n, d);
        let a0 = ALLOCS.load(Ordering::Relaxed);
        (lane_hand::run(kind, &w, calls), ALLOCS.load(Ordering::Relaxed) - a0)
    } else {
        let w = lane_pruv::perf_world(n, d);
        let a0 = ALLOCS.load(Ordering::Relaxed);
        (lane_pruv::run(kind, &w, calls), ALLOCS.load(Ordering::Relaxed) - a0)
    };
    println!("{{\"peak_heap\":{},\"call_allocs\":{allocs},\"check\":{sum}}}", PEAK.load(Ordering::Relaxed));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let num = |k: usize| args[k].parse::<usize>().unwrap();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", lane_hand::case(line), lane_pruv::case(line));
            }
        }
        "perf" => perf(num(2), num(3), num(4), num(5)),
        "mem" => mem(&args[2], &args[3], num(4), num(5), num(6)),
        _ => panic!("usage: cases <file> | perf <rounds> <turns> <delegations> <calls> | mem <lane> <kind> <t> <d> <calls>"),
    }
}
