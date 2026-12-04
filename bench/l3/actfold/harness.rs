#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-DW harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Lists are `_` (empty) or comma-joined, texts `x` + UTF-8
// hex (README.md "Entries").
//   C units text                         -> cut_head, cut_tail: `<hex head>,<hex tail>`
//   F dropped ids titles has_kind kind has_state state has_tool tools targets has_exit exits tails truncs
//                                        -> fold_activity + the host: `<details>|<summary>|<progress>|<attach>` (judge.mjs)
// The host part of an F line runs once per lane with that lane's fns: it walks the per-event slots fold_activity returns,
// makes a detail at the first event of a slot (tool = tool ?? title cut at tool_max, target / outputTail when non-empty
// cut at target_max / output_max, exitCode, outputTruncated) and merges the later events of the slot (tool / target /
// outputTail when non-empty, exitCode, outputTruncated), last-wins; kind / state come from the fold. `progress` is
// absent when no event and no drop made a run. The fold returns Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm; both
// are read through `as_slice()`.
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

// one lane's fold + host
macro_rules! fold {
    ($m:ident, $x:expr) => {{
        let x: &F = &$x;
        let r = $m::fold_activity(&x.ids, &x.has_kind, &x.kind, &x.has_state, &x.state, x.dropped);
        let r = r.as_slice();
        let n = x.ids.len();
        let tail = &r[r.len() - 13..];
        let used = tail[0];
        let kept = used.min($m::activity_max()) as usize;
        let mut det: Vec<Option<Detail>> = (0..kept).map(|_| None).collect();
        for i in 0..n {
            let slot = r[i];
            if slot < 0 { continue; }
            let d = &mut det[slot as usize];
            let target = &x.targets[i];
            let out = &x.tails[i];
            match d {
                None => {
                    let t = &x.titles[i];
                    let tool = if x.has_tool[i] == 1 { x.tools[i].clone() }
                               else { t[..$m::cut_head(t, $m::tool_max()) as usize].to_string() };
                    *d = Some(Detail {
                        tool,
                        target: if target.is_empty() { None }
                                else { Some(target[..$m::cut_head(target, $m::target_max()) as usize].to_string()) },
                        exit: if x.has_exit[i] == 1 { Some(x.exits[i]) } else { None },
                        tail: if out.is_empty() { None }
                              else { Some(out[$m::cut_tail(out, $m::output_max()) as usize..].to_string()) },
                        trunc: x.truncs[i] == 1 });
                }
                Some(e) => {
                    if x.has_tool[i] == 1 && !x.tools[i].is_empty() { e.tool = x.tools[i].clone(); }
                    if !target.is_empty() { e.target = Some(target[..$m::cut_head(target, $m::target_max()) as usize].to_string()); }
                    if x.has_exit[i] == 1 { e.exit = Some(x.exits[i]); }
                    if !out.is_empty() { e.tail = Some(out[$m::cut_tail(out, $m::output_max()) as usize..].to_string()); }
                    if x.truncs[i] == 1 { e.trunc = true; }
                }
            }
        }
        let mut parts: Vec<String> = Vec::new();
        for (q, d) in det.iter().enumerate() {
            let e = d.as_ref().expect("a kept slot without an event");
            let id = x.ids.iter().zip(r.iter()).find(|(_, &s)| s == q as i64).unwrap().0;
            parts.push(format!("{}:{}:{}:{}:{}:{}:{}:{}", hx(id), r[n + 2 * q], r[n + 2 * q + 1], hx(&e.tool),
                e.target.as_ref().map(|s| hx(s)).unwrap_or("-".into()), e.exit.map(|v| v.to_string()).unwrap_or("-".into()),
                e.tail.as_ref().map(|s| hx(s)).unwrap_or("-".into()), if e.trunc { "1" } else { "-" }));
        }
        assert_eq!(r.len(), n + 2 * kept + 13);
        let summary = tail[..11].iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
        let progress = if n == 0 && x.dropped == 0 { "none".to_string() } else {
            let li = tail[12];
            let last = if li >= 0 {
                let t = &x.titles[li as usize];
                t[..$m::cut_head(t, $m::last_max()) as usize].to_string()
            } else { String::new() };
            format!("{}:{}", tail[11], if last.is_empty() { "-".to_string() } else { hx(&last) })
        };
        let attach = match $m::attach_verdict(used, kept as i64) { 0 => "n", 1 => "s", _ => "sd" };
        format!("{}|{}|{}|{}", parts.join(","), summary, progress, attach)
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "C" => {
            let (u, t): (i64, String) = (w[1].parse().unwrap(), unhex(w[2]));
            let h = format!("{},{}", hx(&t[..hand::cut_head(&t, u) as usize]), hx(&t[hand::cut_tail(&t, u) as usize..]));
            let s = format!("{},{}", hx(&t[..sol::cut_head(&t, u) as usize]), hx(&t[sol::cut_tail(&t, u) as usize..]));
            format!("{h}\t{s}")
        }
        "F" => {
            let x = parse_f(&w);
            format!("{}\t{}", fold!(hand, x), fold!(sol, x))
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
// 300-detail cap; n = 1,000,000 reaches SEEN_MAX (the later ids are ignored).
struct P { ids: Vec<String>, has_kind: Vec<i64>, kind: Vec<i64>, has_state: Vec<i64>, state: Vec<i64> }

fn events(n: usize) -> P {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let mut p = P { ids: vec![], has_kind: vec![], kind: vec![], has_state: vec![], state: vec![] };
    let mut pending: Vec<u64> = Vec::new();
    let mut next: u64 = 0;
    while p.ids.len() < n {
        let r = xs(&mut s);
        let (id, st) = if pending.len() < 8 && (r % 2 == 0 || pending.is_empty()) {
            pending.push(next); next += 1; (next - 1, 0)
        } else {
            let k = (r >> 8) as usize % pending.len();
            (pending.swap_remove(k), [1, 1, 1, 2, 3][((r >> 16) % 5) as usize])
        };
        p.ids.push(uuid(id));
        p.has_kind.push(((r >> 24) % 8 != 0) as i64);
        p.kind.push(((r >> 32) % 7) as i64);
        p.has_state.push(((r >> 40) % 16 != 0) as i64);
        p.state.push(st);
    }
    p
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }
fn sum(v: &[i64]) -> u64 { v.iter().map(|&i| (i + 3) as u64).sum::<u64>() + v.len() as u64 * 1_000_000_007 }

fn perf(rounds: usize, n: usize) {
    let x = events(n);
    let xp = &x;
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("fold_hand", Box::new(move || { let p = black_box(xp);
            sum(hand::fold_activity(&p.ids, &p.has_kind, &p.kind, &p.has_state, &p.state, 0).as_slice()) })),
        ("fold_pruv", Box::new(move || { let p = black_box(xp);
            sum(sol::fold_activity(&p.ids, &p.has_kind, &p.kind, &p.has_state, &p.state, 0).as_slice()) })),
    ];
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut s = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            s = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{s}}}",
            m as f64 / n as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
