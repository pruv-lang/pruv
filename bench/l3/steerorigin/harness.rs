#![allow(dead_code, unused_imports)]
// LMAP-ACR harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes;
// `mem <M|L> <lane>` builds one lane's inputs, runs it once and prints its allocations and peak heap (run.py reads the
// max RSS). The compiled Pruv module and hand Rust are the SOL / HAND path slots.
// A case line is space-separated words, texts as `x` + hex of the UTF-8 bytes, bools 0/1, approvals 0/1/2:
//   sender  `-` (absent) | `L <scheduled>` | `R <device> <ai>` | `A <session> <turn> <chain> <count> <root sender>`
//   ai      `h` (no ai) | `a` (ai, no title) | `t <title>`
//   budget  `-` | `B <session> <budget>`
//   turn    `-` | `U <sender> <approval or -> <budget>`
//   claim   `-` | `M <live> <sender>`
//   cases   S a b | N a b | A turn claim from | T turn claim from approval budget | C claim turn from | R claim from
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::str::SplitAsciiWhitespace as Words;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(n: usize) { let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64; PEAK.fetch_max(now, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); grow(n); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn next<'a>(w: &mut Words<'a>) -> &'a str { w.next().expect("word") }
fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn text(w: &mut Words) -> String { unhex(next(w)) }

// the values of one module, read from the words; the same code for both (`None` is an absent sender)
macro_rules! readers {
    ($r:ident, $m:ident) => {
        mod $r {
            use super::{$m, next, text, Words};
            pub fn approval_of(word: &str) -> $m::Approval {
                match word { "0" => $m::Approval::Ask, "1" => $m::Approval::Workspace, "2" => $m::Approval::Full, _ => panic!("approval") }
            }
            pub fn code(a: $m::Approval) -> u8 {
                match a { $m::Approval::Ask => 0, $m::Approval::Workspace => 1, $m::Approval::Full => 2 }
            }
            fn ai(w: &mut Words) -> $m::RemoteAi {
                match next(w) { "h" => $m::RemoteAi::Human, "a" => $m::RemoteAi::Ai, "t" => $m::RemoteAi::AiTitled(text(w)), _ => panic!("ai") }
            }
            fn root(w: &mut Words) -> $m::Root {
                match next(w) {
                    "L" => $m::Root::Local(next(w) == "1"),
                    "R" => { let d = text(w); $m::Root::Remote(d, ai(w)) }
                    _ => panic!("root"),
                }
            }
            pub fn sender(w: &mut Words) -> Option<$m::SentFrom> {
                match next(w) {
                    "-" => None,
                    "L" => Some($m::SentFrom::Local(next(w) == "1")),
                    "R" => { let d = text(w); Some($m::SentFrom::Remote(d, ai(w))) }
                    "A" => {
                        let (s, t, c) = (text(w), text(w), text(w));
                        let n: usize = next(w).parse().unwrap();
                        Some($m::SentFrom::Ai(s, t, c, n, root(w)))
                    }
                    _ => panic!("sender"),
                }
            }
            pub fn approval(w: &mut Words) -> Option<$m::Approval> {
                match next(w) { "-" => None, x => Some(approval_of(x)) }
            }
            pub fn budget(w: &mut Words) -> Option<$m::BudgetRef> {
                match next(w) {
                    "-" => None,
                    "B" => { let session_id = text(w); Some($m::BudgetRef { session_id, budget_id: text(w) }) }
                    _ => panic!("budget"),
                }
            }
        }
    };
}
readers!(rh, hand);
readers!(rp, sol);

// hand side: an absent turn / claim / sender is None
fn h_turn(w: &mut Words) -> Option<hand::Turn> {
    match next(w) {
        "-" => None,
        _ => { let sent_from = rh::sender(w); let approval = rh::approval(w); Some(hand::Turn { sent_from, approval, budget: rh::budget(w) }) }
    }
}
fn h_claim(w: &mut Words) -> Option<hand::Claim> {
    match next(w) {
        "-" => None,
        _ => { let live = next(w).parse().unwrap(); Some(hand::Claim { from: rh::sender(w).expect("claim from"), live }) }
    }
}
// Pruv side: an absent sender is SentFrom::Absent, an absent turn / claim is `false` plus an empty record
fn p_sender(w: &mut Words) -> sol::SentFrom { rp::sender(w).unwrap_or(sol::SentFrom::Absent) }
fn p_turn(w: &mut Words) -> (bool, sol::Turn) {
    match next(w) {
        "-" => (false, sol::Turn { sent_from: sol::SentFrom::Absent, approval: None, budget: None }),
        _ => { let sent_from = p_sender(w); let approval = rp::approval(w); (true, sol::Turn { sent_from, approval, budget: rp::budget(w) }) }
    }
}
fn p_claim(w: &mut Words) -> (bool, sol::Claim) {
    match next(w) {
        "-" => (false, sol::Claim { from: sol::SentFrom::Absent, live: 0 }),
        _ => { let live = next(w).parse().unwrap(); (true, sol::Claim { from: p_sender(w), live }) }
    }
}

struct HSteer { turn: Option<hand::Turn>, claim: Option<hand::Claim>, from: Option<hand::SentFrom>, approval: hand::Approval,
                budget: Option<hand::BudgetRef> }
struct PSteer { turn: bool, t: sol::Turn, claimed: bool, claim: sol::Claim, from: sol::SentFrom, approval: sol::Approval,
                budget: Option<sol::BudgetRef> }

fn h_steer(w: &mut Words) -> HSteer {
    let turn = h_turn(w);
    let claim = h_claim(w);
    let from = rh::sender(w);
    let approval = rh::approval_of(next(w));
    HSteer { turn, claim, from, approval, budget: rh::budget(w) }
}
fn p_steer(w: &mut Words) -> PSteer {
    let (turn, t) = p_turn(w);
    let (claimed, claim) = p_claim(w);
    let from = p_sender(w);
    let approval = rp::approval_of(next(w));
    PSteer { turn, t, claimed, claim, from, approval, budget: rp::budget(w) }
}

fn h_same(p: &(Option<hand::SentFrom>, Option<hand::SentFrom>)) -> bool { hand::same_sent_from(p.0.as_ref(), p.1.as_ref()) }
fn p_same(p: &(sol::SentFrom, sol::SentFrom)) -> bool { sol::same_sent_from(&p.0, &p.1) }
fn h_steerable(x: &HSteer) -> bool {
    hand::steerable_origin(x.turn.as_ref(), x.claim.as_ref(), x.from.as_ref(), x.approval, &x.budget)
}
fn p_steerable(x: &PSteer) -> bool {
    sol::steerable_origin(x.turn, &x.t, x.claimed, &x.claim, &x.from, x.approval, &x.budget)
}

fn case(line: &str) -> String {
    let mut w = line.split_ascii_whitespace();
    let kind = next(&mut w);
    let mut v = w.clone();
    let b = |x: bool| (x as u8).to_string();
    let (h, p) = match kind {
        "S" => {
            let x = (rh::sender(&mut w), rh::sender(&mut w));
            let y = (p_sender(&mut v), p_sender(&mut v));
            (b(h_same(&x)), b(p_same(&y)))
        }
        "N" => {
            let (x, y) = (next(&mut w), next(&mut w));
            (rh::code(hand::narrower_approval(rh::approval_of(x), rh::approval_of(y))).to_string(),
             rp::code(sol::narrower_approval(rp::approval_of(x), rp::approval_of(y))).to_string())
        }
        "A" => {
            let (turn, claim, from) = (h_turn(&mut w), h_claim(&mut w), rh::sender(&mut w));
            let ((t_in, t), (claimed, c), f) = (p_turn(&mut v), p_claim(&mut v), p_sender(&mut v));
            (b(hand::adoptable_origin(turn.as_ref(), claim.as_ref(), from.as_ref())),
             b(sol::adoptable_origin(t_in, &t, claimed, &c, &f)))
        }
        "T" => (b(h_steerable(&h_steer(&mut w))), b(p_steerable(&p_steer(&mut v)))),
        "C" => {
            let (claim, turn, from) = (h_claim(&mut w), h_turn(&mut w).expect("turn"), rh::sender(&mut w));
            let ((claimed, c), (_, t), f) = (p_claim(&mut v), p_turn(&mut v), p_sender(&mut v));
            (hand::claim_origin(claim.as_ref(), &turn, from.as_ref()).to_string(), sol::claim_origin(claimed, &c, &t, &f).to_string())
        }
        "R" => {
            let (claim, from) = (h_claim(&mut w), rh::sender(&mut w));
            let ((claimed, c), f) = (p_claim(&mut v), p_sender(&mut v));
            (hand::release_claim(claim.as_ref(), from.as_ref()).to_string(), sol::release_claim(claimed, &c, &f).to_string())
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf: the inputs are drawn as case-line words, then
// read into each side's types, so both lanes see the same values
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn hx(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{b:02x}")); } o }
fn uuid(s: &mut u64) -> String {
    let (a, b) = (xs(s), xs(s));
    hx(&format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xffff, b >> 48, b & 0xffff_ffff_ffff))
}

struct Ids { sess: Vec<String>, turn: Vec<String>, chain: Vec<String>, dev: Vec<String> }

// a sender of a random kind over small UUID pools (so same-origin pairs occur): local / remote / remote ai
fn gen_root(s: &mut u64, ids: &Ids) -> String {
    let r = xs(s);
    let dev = &ids.dev[((r >> 8) % 3) as usize];
    match r % 4 {
        0 | 1 => format!("L {}", ((r >> 8) % 3 == 0) as u8),
        2 => format!("R {dev} h"),
        _ => if (r >> 12) % 2 == 0 { format!("R {dev} a") } else { format!("R {dev} t {}", hx("다른 대화")) },
    }
}
fn ai_sender(ids: &Ids, r: u64, count: u64, root: &str) -> String {
    format!("A {} {} {} {count} {root}", ids.sess[((r >> 8) % 3) as usize], ids.turn[((r >> 12) % 3) as usize],
            ids.chain[((r >> 16) % 3) as usize])
}
// none / a root sender / an ai sender
fn gen_snd(s: &mut u64, ids: &Ids) -> String {
    let r = xs(s);
    if r % 10 == 0 { return "-".to_string(); }
    let root = gen_root(s, ids);
    if r % 10 < 5 { return root; }
    ai_sender(ids, r, 1 + ((r >> 20) % 5), &root)
}

const POOL: usize = 1024;

fn pool_words() -> (Vec<String>, Vec<String>) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let ids = Ids { sess: (0..3).map(|_| uuid(&mut s)).collect(), turn: (0..3).map(|_| uuid(&mut s)).collect(),
                    chain: (0..3).map(|_| uuid(&mut s)).collect(), dev: (0..3).map(|_| uuid(&mut s)).collect() };
    let mut same = Vec::new();
    let mut steers = Vec::new();
    for _ in 0..POOL {
        let a = gen_snd(&mut s, &ids);
        let b = if xs(&mut s) % 2 == 0 { a.clone() } else { gen_snd(&mut s, &ids) };
        same.push(format!("{a} {b}"));
        let root = gen_root(&mut s, &ids);
        let r = xs(&mut s);
        let t_is_ai = r % 2 == 0;
        let t = if t_is_ai { ai_sender(&ids, r, 1 + ((r >> 20) % 5), &root) } else { gen_snd(&mut s, &ids) };
        let r = xs(&mut s);
        // from: the turn's root (a person of the same device), a first ai step of the same session, or any sender
        let f = match r % 3 {
            0 if t_is_ai => root.clone(),
            1 if t_is_ai => { let w: Vec<&str> = t.split(' ').collect(); format!("A {} {} {} {} {root}", w[1], w[2], w[3], 1 + ((r >> 4) % 2)) }
            _ => gen_snd(&mut s, &ids),
        };
        let bud = |k: u64| if k % 3 == 0 { "-".to_string() } else { format!("B {} {}", ids.sess[(k % 3) as usize], ids.sess[((k >> 2) % 2) as usize]) };
        let ta = match (r >> 12) % 4 { 0 => "-".to_string(), k => (k - 1).to_string() };
        let turn = if (r >> 8) % 16 == 0 { "-".to_string() } else { format!("U {t} {ta} {}", bud(r >> 16)) };
        let claim = if (r >> 20) % 4 == 0 { format!("M 1 {}", gen_root(&mut s, &ids)) } else { "-".to_string() };
        steers.push(format!("{turn} {claim} {f} {} {}", (r >> 22) % 3, bud(r >> 24)));
    }
    (same, steers)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

type Lane = Box<dyn Fn() -> u64>;
const LANES: [&str; 4] = ["same_hand", "same_pruv", "steer_hand", "steer_pruv"];

fn calls(cell: &str) -> usize { if cell == "M" { 10_000 } else { 1_000_000 } }

// the inputs of one lane, built once outside every timed loop
fn lane(name: &str, n: usize) -> Lane {
    let (same, steers) = pool_words();
    match name {
        "same_hand" => {
            let p: Vec<_> = same.iter().map(|l| { let mut w = l.split_ascii_whitespace(); (rh::sender(&mut w), rh::sender(&mut w)) }).collect();
            Box::new(move || (0..n).map(|i| h_same(black_box(&p[i % POOL])) as u64).sum())
        }
        "same_pruv" => {
            let p: Vec<_> = same.iter().map(|l| { let mut w = l.split_ascii_whitespace(); (p_sender(&mut w), p_sender(&mut w)) }).collect();
            Box::new(move || (0..n).map(|i| p_same(black_box(&p[i % POOL])) as u64).sum())
        }
        "steer_hand" => {
            let p: Vec<_> = steers.iter().map(|l| h_steer(&mut l.split_ascii_whitespace())).collect();
            Box::new(move || (0..n).map(|i| h_steerable(black_box(&p[i % POOL])) as u64).sum())
        }
        "steer_pruv" => {
            let p: Vec<_> = steers.iter().map(|l| p_steer(&mut l.split_ascii_whitespace())).collect();
            Box::new(move || (0..n).map(|i| p_steerable(black_box(&p[i % POOL])) as u64).sum())
        }
        _ => panic!("lane {name}"),
    }
}

// allocations and peak heap of building the inputs and one run
fn mem(cell: &str, name: &str) {
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let run = lane(name, calls(cell));
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn perf(rounds: usize, cell: &str) {
    let lanes: Vec<(&str, Lane)> = LANES.iter().map(|&l| (l, lane(l, calls(cell)))).collect();
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, m, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{sum}}}");
        }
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
        "mem" => mem(&args[2], &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L> | mem <M|L> <lane>"),
    }
}
