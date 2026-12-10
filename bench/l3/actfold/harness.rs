#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-DW / LMAP-ABQ harness. The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Lists are `_` (empty) or
// comma-joined, texts `x` + UTF-8 hex (README.md "Entries"); this wire form and the conversion to each lane's
// `Activity` rows live only here.
//   `cases <file>` prints `<hand>\t<pruv>` per case line:
//   C units text                         -> cut_head, cut_tail: `<hex head>,<hex tail>`
//   A total kept                         -> attach: `n`, `s` or `sd`
//   F dropped ids titles has_kind kind has_state state has_tool tools targets has_exit exits tails truncs
//                                        -> fold_activity + the host: `<details>|<summary>|<progress>|<attach>` (judge.mjs)
//   `perf <rounds>` times both lanes per cell; `mem <cell> hand|pruv` runs one cell once and prints its allocation
//   count and peak heap.
// The host part of an F line runs once per lane with that lane's fns: it walks `seen`, makes a detail at the first event
// of a kept slot (tool = tool ?? title cut at tool_max, target / outputTail when non-empty cut at target_max /
// output_max, exitCode, outputTruncated) and merges the later events of the slot (tool / target / outputTail when
// non-empty, exitCode, outputTruncated), last-wins; kind / state come from the fold. `progress` is absent when no event
// and no drop made a run.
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
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{:02x}", b)); } o }
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn ints(w: &str) -> Vec<i64> { items(w).iter().map(|x| x.parse().unwrap()).collect() }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }

struct F {
    dropped: i64, ids: Vec<String>, titles: Vec<String>, has_kind: Vec<i64>, kind: Vec<i64>, has_state: Vec<i64>,
    state: Vec<i64>, has_tool: Vec<i64>, tools: Vec<String>, targets: Vec<String>, has_exit: Vec<i64>, exits: Vec<i64>,
    tails: Vec<String>, truncs: Vec<i64>,
}

fn parse_f(w: &[&str]) -> F {
    F { dropped: w[1].parse().unwrap(), ids: texts(w[2]), titles: texts(w[3]), has_kind: ints(w[4]), kind: ints(w[5]),
        has_state: ints(w[6]), state: ints(w[7]), has_tool: ints(w[8]), tools: texts(w[9]), targets: texts(w[10]),
        has_exit: ints(w[11]), exits: ints(w[12]), tails: texts(w[13]), truncs: ints(w[14]) }
}

struct Detail { tool: String, target: Option<String>, exit: Option<i64>, tail: Option<String>, trunc: bool }

// one lane's conversions, fold + host; `$s` is the hand's `summary` field (Pruv's Fold carries those fields flat)
macro_rules! lane {
    ($name:ident, $m:ident $(, $s:ident)?) => {
        mod $name {
            use super::{hx, Detail, F};
            use super::$m as m;

            fn kind(v: usize) -> m::Kind {
                match v { 0 => m::Kind::Read, 1 => m::Kind::Search, 2 => m::Kind::List, 3 => m::Kind::Command,
                          4 => m::Kind::Web, 5 => m::Kind::Edit, 6 => m::Kind::Other, _ => panic!("kind {v}") }
            }
            fn state(v: usize) -> m::State {
                match v { 0 => m::State::Started, 1 => m::State::Ok, 2 => m::State::Error, 3 => m::State::Unknown,
                          _ => panic!("state {v}") }
            }
            fn kind_no(k: m::Kind) -> usize {
                match k { m::Kind::Read => 0, m::Kind::Search => 1, m::Kind::List => 2, m::Kind::Command => 3,
                          m::Kind::Web => 4, m::Kind::Edit => 5, m::Kind::Other => 6 }
            }
            fn state_no(s: m::State) -> usize {
                match s { m::State::Started => 0, m::State::Ok => 1, m::State::Error => 2, m::State::Unknown => 3 }
            }
            fn attach_text(total: usize, kept: usize) -> &'static str {
                match m::attach(total, kept) { m::Attach::Nothing => "n", m::Attach::Summary => "s", m::Attach::Details => "sd" }
            }
            pub fn activity(id: String, k: Option<usize>, s: Option<usize>) -> m::Activity {
                m::Activity { id, kind: k.map(kind), state: s.map(state) }
            }

            pub fn cut(units: usize, t: &str) -> String {
                format!("{},{}", hx(&t[..m::cut_head(t, units)]), hx(&t[m::cut_tail(t, units)..]))
            }

            pub fn attach(total: usize, kept: usize) -> String { attach_text(total, kept).to_string() }

            pub fn fold(x: &F) -> String {
                let n = x.ids.len();
                let events: Vec<m::Activity> = (0..n).map(|i| activity(x.ids[i].clone(),
                    if x.has_kind[i] == 1 { Some(x.kind[i] as usize) } else { None },
                    if x.has_state[i] == 1 { Some(x.state[i] as usize) } else { None })).collect();
                let r = m::fold_activity(&events, x.dropped == 1);
                let sum = &r$(.$s)?;
                assert_eq!(r.seen.len(), n);
                assert_eq!(r.details.len(), sum.total.min(m::activity_max()));
                let mut det: Vec<Option<(usize, Detail)>> = (0..r.details.len()).map(|_| None).collect();
                for i in 0..n {
                    let slot = match r.seen[i] { m::Seen::Kept(slot) => slot, _ => continue };
                    let target = &x.targets[i];
                    let out = &x.tails[i];
                    match &mut det[slot] {
                        d @ None => {
                            let t = &x.titles[i];
                            let tool = if x.has_tool[i] == 1 { x.tools[i].clone() }
                                       else { t[..m::cut_head(t, m::tool_max())].to_string() };
                            *d = Some((i, Detail {
                                tool,
                                target: if target.is_empty() { None }
                                        else { Some(target[..m::cut_head(target, m::target_max())].to_string()) },
                                exit: if x.has_exit[i] == 1 { Some(x.exits[i]) } else { None },
                                tail: if out.is_empty() { None }
                                      else { Some(out[m::cut_tail(out, m::output_max())..].to_string()) },
                                trunc: x.truncs[i] == 1 }));
                        }
                        Some((_, e)) => {
                            if x.has_tool[i] == 1 && !x.tools[i].is_empty() { e.tool = x.tools[i].clone(); }
                            if !target.is_empty() { e.target = Some(target[..m::cut_head(target, m::target_max())].to_string()); }
                            if x.has_exit[i] == 1 { e.exit = Some(x.exits[i]); }
                            if !out.is_empty() { e.tail = Some(out[m::cut_tail(out, m::output_max())..].to_string()); }
                            if x.truncs[i] == 1 { e.trunc = true; }
                        }
                    }
                }
                let mut parts: Vec<String> = Vec::new();
                for (q, d) in det.iter().enumerate() {
                    let (first, e) = d.as_ref().expect("a kept slot without an event");
                    parts.push(format!("{}:{}:{}:{}:{}:{}:{}:{}", hx(&x.ids[*first]), kind_no(r.details[q].kind),
                        state_no(r.details[q].state), hx(&e.tool), e.target.as_ref().map(|s| hx(s)).unwrap_or("-".into()),
                        e.exit.map(|v| v.to_string()).unwrap_or("-".into()),
                        e.tail.as_ref().map(|s| hx(s)).unwrap_or("-".into()), if e.trunc { "1" } else { "-" }));
                }
                let summary = [sum.total, sum.read, sum.search, sum.list, sum.command, sum.web, sum.edit, sum.other,
                    sum.failed, sum.unconfirmed, sum.capped as usize].iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
                let progress = if n == 0 && x.dropped == 0 { "none".to_string() } else {
                    let last = match r.last {
                        Some(li) => { let t = &x.titles[li]; t[..m::cut_head(t, m::last_max())].to_string() }
                        None => String::new(),
                    };
                    format!("{}:{}", r.tools, if last.is_empty() { "-".to_string() } else { hx(&last) })
                };
                format!("{}|{}|{}|{}", parts.join(","), summary, progress, attach_text(sum.total, r.details.len()))
            }

            // a checksum that reads every part of the result
            pub fn run(events: &Vec<m::Activity>) -> u64 {
                let r = m::fold_activity(events, false);
                let sum = &r$(.$s)?;
                let mut c = (sum.total + 3 * sum.read + 5 * sum.search + 7 * sum.list + 11 * sum.command + 13 * sum.web
                    + 17 * sum.edit + 19 * sum.other + 23 * sum.failed + 29 * sum.unconfirmed) as u64
                    + sum.capped as u64 + r.tools as u64 * 31 + r.last.map_or(0, |v| v as u64 + 1) * 37;
                for s in r.seen.iter() {
                    c = c.wrapping_mul(131).wrapping_add(match *s {
                        m::Seen::Kept(v) => v as u64 + 3, m::Seen::NoDetail => 2, m::Seen::Ignored => 1 });
                }
                for d in r.details.iter() {
                    c = c.wrapping_mul(131).wrapping_add((kind_no(d.kind) * 4 + state_no(d.state)) as u64);
                }
                c
            }
        }
    };
}
lane!(lane_hand, hand, summary);
lane!(lane_pruv, sol);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "C" => {
            let (u, t): (usize, String) = (w[1].parse().unwrap(), unhex(w[2]));
            format!("{}\t{}", lane_hand::cut(u, &t), lane_pruv::cut(u, &t))
        }
        "A" => {
            let (t, k): (usize, usize) = (w[1].parse().unwrap(), w[2].parse().unwrap());
            format!("{}\t{}", lane_hand::attach(t, k), lane_pruv::attach(t, k))
        }
        "F" => {
            let x = parse_f(&w);
            format!("{}\t{}", lane_hand::fold(&x), lane_pruv::fold(&x))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(u: u64) -> String {
    let (a, b) = (u.wrapping_mul(0x9E3779B97F4A7C15), u.wrapping_mul(0xC2B2AE3D27D4EB4F));
    format!("call_{:08x}{:04x}{:04x}{:012x}", a >> 32, (a >> 16) & 0xffff, b >> 48, b & 0xffff_ffff_ffff)
}

// n events over n/2 ids: each id starts (state started) and later ends (ok / error / unknown, sometimes a kind change),
// the end 0..8 events after the start; ~1/8 of the events carry no kind. n = 10,000 stays under SEEN_MAX and passes the
// 300-detail cap; n = 1,000,000 reaches SEEN_MAX (the later ids are ignored). n = 1 is the tiny cell.
type Event = (String, Option<usize>, Option<usize>);

fn events(n: usize) -> Vec<Event> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let mut p: Vec<Event> = Vec::with_capacity(n);
    let mut pending: Vec<u64> = Vec::new();
    let mut next: u64 = 0;
    while p.len() < n {
        let r = xs(&mut s);
        let (id, st) = if pending.len() < 8 && (r % 2 == 0 || pending.is_empty()) {
            pending.push(next); next += 1; (next - 1, 0)
        } else {
            let k = (r >> 8) as usize % pending.len();
            (pending.swap_remove(k), [1, 1, 1, 2, 3][((r >> 16) % 5) as usize])
        };
        let kind = if (r >> 24) % 8 != 0 { Some(((r >> 32) % 7) as usize) } else { None };
        let state = if (r >> 40) % 16 != 0 { Some(st) } else { None };
        p.push((uuid(id), kind, state));
    }
    p
}

// (name, events, calls per round)
const CELLS: [(&str, usize, usize); 3] = [("fold tiny", 1, 100_000), ("fold M", 10_000, 20), ("fold L", 1_000_000, 1)];

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn smoke(rounds: usize) {
    for (name, n, reps) in CELLS {
        let src = events(n);
        let h: Vec<hand::Activity> = src.iter().map(|e| lane_hand::activity(e.0.clone(), e.1, e.2)).collect();
        let p: Vec<sol::Activity> = src.iter().map(|e| lane_pruv::activity(e.0.clone(), e.1, e.2)).collect();
        assert_eq!(lane_hand::run(&h), lane_pruv::run(&p), "checksum {name}");
        let time_h = || { let t = Instant::now(); for _ in 0..reps { black_box(lane_hand::run(black_box(&h))); } t.elapsed().as_nanos() };
        let time_p = || { let t = Instant::now(); for _ in 0..reps { black_box(lane_pruv::run(black_box(&p))); } t.elapsed().as_nanos() };
        time_h();
        time_p();
        let (mut th, mut tp) = (Vec::new(), Vec::new());
        for round in 0..rounds {
            if round % 2 == 0 { th.push(time_h()); tp.push(time_p()); } else { tp.push(time_p()); th.push(time_h()); }
        }
        let (th, tp) = (median(th), median(tp));
        println!("smoke {name}: {:.3}x Pruv/hand (median ns pruv {tp} hand {th}, {rounds} rounds)", tp as f64 / th as f64);
    }
}

// one call of one cell: allocations and peak heap above the input
fn memory(cell: usize, lane: &str) {
    let (name, n, _) = CELLS[cell];
    let src = events(n);
    let measure = |f: &dyn Fn() -> u64| {
        let before = ALLOCS.load(Ordering::Relaxed);
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        black_box(f());
        let allocs = ALLOCS.load(Ordering::Relaxed) - before;
        let peak = PEAK.load(Ordering::Relaxed) - base;
        println!("{} {allocs} {peak}", name.replace(' ', "_"));
    };
    if lane == "hand" {
        let h: Vec<hand::Activity> = src.into_iter().map(|e| lane_hand::activity(e.0, e.1, e.2)).collect();
        measure(&|| lane_hand::run(black_box(&h)));
    } else {
        let p: Vec<sol::Activity> = src.into_iter().map(|e| lane_pruv::activity(e.0, e.1, e.2)).collect();
        measure(&|| lane_pruv::run(black_box(&p)));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => smoke(args[2].parse().unwrap()),
        "mem" => memory(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> | mem <cell> hand|pruv"),
    }
}
