#![allow(dead_code, unused_imports)]
// LMAP-NU harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust hand/clipsheets.rs. The host steps (joining the clip ids into text +
// i64 ends, expanding the plan into the result list, the per-clip fallback of a failed render) run here; the decisions
// (grouping, order, sheet batching, first frame, ai flag) are the module's.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/clipsheets.rs"] pub mod clipsheets;
}
use hand::clipsheets as hd;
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

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
// A text as the judge prints it: hex up to 64 bytes, else `#<bytes>:<FNV-1a 32 hex>` (judge.mjs dig).
fn dig(b: &[u8]) -> String {
    if b.len() <= 64 { return hx(b); }
    let mut h: u32 = 0x811c9dc5;
    for &c in b { h ^= c as u32; h = h.wrapping_mul(0x01000193); }
    format!("#{}:{:08x}", b.len(), h)
}

// One parsed frame / plain item of a case.
struct Item { clip: String, scene: bool, ms: i64, card: bool, ai: bool }
fn parse_items(w: &str) -> Vec<Item> {
    if w == "-" { return Vec::new(); }
    w.split(',').map(|tok| {
        if tok == "p" { return Item { clip: String::new(), scene: false, ms: 0, card: false, ai: false }; }
        let f: Vec<&str> = tok[1..].split('.').collect();
        Item { clip: unhex(f[0]), scene: true, ms: f[1].parse().unwrap(), card: f[2] == "1", ai: f[3] == "1" }
    }).collect()
}

// The module's plan for the items (joined clip ids + cumulative ends, flag arrays).
struct Arrays { ids: String, ends: Vec<i64>, scene: Vec<i64>, ms: Vec<i64>, card: Vec<i64>, ai: Vec<i64> }
fn arrays(items: &[Item]) -> Arrays {
    let mut a = Arrays { ids: String::new(), ends: Vec::new(), scene: Vec::new(), ms: Vec::new(), card: Vec::new(), ai: Vec::new() };
    for it in items {
        a.ids.push_str(&it.clip);
        a.ends.push(a.ids.len() as i64);
        a.scene.push(it.scene as i64);
        a.ms.push(it.ms);
        a.card.push(it.card as i64);
        a.ai.push(it.ai as i64);
    }
    a
}

// One case on one lane. Forms (judge.mjs prints the same):
// P <items> <fails>   sheetAttachments over the items: `,`-joined `P<name>` / `S<n>[<number>:<name>+..]c=..;d=..;v=..;i=..;a=..`
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        assert_eq!(w[0], "P");
        let items = parse_items(w[1]);
        let fails: Vec<String> = if w[2] == "-" { Vec::new() } else { w[2].split(',').map(unhex).collect() };
        let a = arrays(&items);
        let plan = $m::sheet_plan(&a.ids, &a.ends, &a.scene, &a.ms);
        let plan = plan.as_slice();
        let mut out: Vec<String> = Vec::new();
        let mut at = 0usize;
        while at < plan.len() {
            let kind = plan[at];
            let i = plan[at + 1] as usize;
            let failed = fails.contains(&items[i].clip);
            match kind {
                0 => { out.push(format!("Pa{i}")); at += 2; }
                1 => {
                    let n = plan[at + 2] as usize;
                    let sorted = &plan[at + 3..at + 3 + n];
                    at += 3 + n;
                    if failed { out.push(format!("Pa{i}")); continue; }
                    let first = sorted[$m::first_frame(&a.card, sorted) as usize] as usize;
                    let sheets = $m::sheet_count(n as i64);
                    for s in 1..=sheets {
                        let from = $m::sheet_from(s);
                        let to = $m::sheet_to(n as i64, s);
                        let cells: Vec<String> = (from..to).enumerate()
                            .map(|(index, k)| format!("{}:a{}", $m::cell_number(from, index as i64), sorted[k as usize])).collect();
                        let ai = $m::part_ai(&a.ai, sorted, from, to);
                        out.push(format!("S{s}[{}]c={};d={};v=v{first};i={};a={}", cells.join("+"), dig(items[i].clip.as_bytes()),
                            sorted[0] + 1000, if items[first].card { format!("card{first}") } else { "-".to_string() }, ai as i64));
                    }
                }
                _ => { if failed { out.push(format!("Pa{i}")); } at += 2; }
            }
        }
        if out.is_empty() { "-".to_string() } else { out.join(",") }
    }};
}

// Perf cells (brief): plan L 20,000 attachments / 500 clips mixed with plain files, plan M 200, one tiny cell_range
// (loop inside the timer, smoke only). Deterministic inputs.
fn rng(seed: u64) -> impl FnMut() -> u64 { let mut s = seed; move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s } }

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time(name: &str, n: usize, rounds: usize, f: &dyn Fn() -> u64) {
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
    println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
        m as f64 / n as f64);
}

macro_rules! lanes {
    ($name:expr, $n:expr, $rounds:expr, |$m:ident| $body:expr) => {{
        { use hd as $m; time(&format!("{}_hand", $name), $n, $rounds, &|| $body); }
        { use sol as $m; time(&format!("{}_pruv", $name), $n, $rounds, &|| $body); }
    }};
}

fn perf_items(n: usize, clips: u64, next: &mut impl FnMut() -> u64) -> Arrays {
    let items: Vec<Item> = (0..n).map(|i| {
        let r = next();
        if r % 7 == 0 { return Item { clip: String::new(), scene: false, ms: 0, card: false, ai: false }; }
        Item { clip: format!("clip-{:04}-{:08x}", (r >> 8) % clips, (r >> 8) % clips * 2654435761), scene: true,
            ms: (i as i64) * 1000 + (r % 700) as i64 - 350, card: r % 11 == 0, ai: r % 13 == 0 }
    }).collect();
    arrays(&items)
}

fn perf(rounds: usize, cell: &str) {
    let mut next = rng(0x9E3779B97F4A7C15);
    match cell {
        "plan_l" | "plan_m" => {
            let (n, clips) = if cell == "plan_l" { (20_000, 500) } else { (200, 20) };
            let a = perf_items(n, clips, &mut next);
            lanes!(format!("sheet_plan {}", if cell == "plan_l" { "L" } else { "M" }), n, rounds,
                |m| m::sheet_plan(black_box(&a.ids), black_box(&a.ends), black_box(&a.scene), black_box(&a.ms))
                    .as_slice().iter().map(|&x| x as u64).sum());
        }
        "range" => {
            let n = 1_000_000;
            lanes!("cell_range", n, rounds, |m| (0..n as i64).map(|i| {
                let frames = black_box(i % 41 + 1);
                let s = black_box(i % 11 + 1);
                (m::sheet_count(frames) + m::sheet_from(s) + m::sheet_to(frames, s) + m::cell_number(s, i % 4)) as u64
            }).sum());
        }
        _ => panic!("bad cell {cell}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            let mut out = String::new();
            for line in text.lines() {
                out.push_str(&case!(hd, line));
                out.push('\t');
                out.push_str(&case!(sol, line));
                out.push('\n');
            }
            print!("{out}");
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
