#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-ACH harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes;
// `rss <n> <lane>` runs one lane once in its own process and prints its max RSS. The compiled Pruv module is @SOL@, the
// hand Rust is @HAND@. A case line is `C orders created_at ids folder_ids`; a list is `_` (empty) or comma-joined, an
// absent order is `-`, texts are `x` + UTF-8 hex. The output is `<sorted>|<code>|<at>|<plan>|<changed>` as judge.mjs
// prints it: the Reorder variant maps to code / at only here.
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

#[repr(C)]
struct Usage { times: [i64; 4], maxrss: i64, rest: [i64; 13] }
extern "C" { fn getrusage(who: i32, usage: *mut Usage) -> i32; }

fn max_rss_bytes() -> i64 {
    let mut usage = Usage { times: [0; 4], maxrss: 0, rest: [0; 13] };
    assert_eq!(unsafe { getrusage(0, &mut usage) }, 0);
    if cfg!(target_os = "macos") { usage.maxrss } else { usage.maxrss * 1024 }
}

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }
fn join(v: &[usize]) -> String { v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") }

struct In { orders: Vec<Option<i64>>, created_at: Vec<String>, ids: Vec<String>, folder_ids: Vec<String> }

macro_rules! folders_of {
    ($m:ident, $x:expr) => {
        (0..$x.ids.len()).map(|i| $m::Folder { id: $x.ids[i].clone(), created_at: $x.created_at[i].clone(),
                                               order: $x.orders[i] }).collect::<Vec<_>>()
    };
}

macro_rules! out {
    ($m:ident, $x:expr) => {{
        let x: &In = &$x;
        let folders = folders_of!($m, x);
        let sorted = join(&$m::sorted_folders(&folders));
        let (code, at, plan, changed) = match $m::reorder_plan(&folders, &x.folder_ids) {
            $m::Reorder::Planned(order, changed) => (0, -1, join(&order), join(&changed)),
            $m::Reorder::NotFound(at) => (1, at as i64, String::new(), String::new()),
            $m::Reorder::Duplicate(at) => (2, at as i64, String::new(), String::new()),
        };
        format!("{sorted}|{code}|{at}|{plan}|{changed}")
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    assert_eq!(w[0], "C", "bad case {line}");
    let orders = items(w[1]).iter().map(|o| if *o == "-" { None } else { Some(o.parse().unwrap()) }).collect();
    let x = In { orders, created_at: texts(w[2]), ids: texts(w[3]), folder_ids: texts(w[4]) };
    format!("{}\t{}", out!(hand, x), out!(sol, x))
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(u: u64) -> String {
    let (a, b) = (u.wrapping_mul(0x9E3779B97F4A7C15), u.wrapping_mul(0xC2B2AE3D27D4EB4F));
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xffff, b >> 48, b & 0xffff_ffff_ffff)
}

// n folders: half hold an order (a shuffled 0..n/2), createdAt ISO times a few seconds apart (some equal), uuid ids;
// folder_ids moves a tenth of the folders (distinct, all known), as a drag of a block in the sidebar would.
fn folders(n: usize) -> In {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let mut x = In { orders: vec![], created_at: vec![], ids: vec![], folder_ids: vec![] };
    let mut t: u64 = 1_700_000_000;
    for i in 0..n {
        let r = xs(&mut s);
        x.orders.push(if i % 2 == 0 { Some(((r >> 3) % (n as u64 / 2 + 1)) as i64) } else { None });
        t += (r >> 20) % 4;
        x.created_at.push(format!("2026-11-{:02}T{:02}:{:02}:{:02}.000Z", 1 + (t / 86400) % 28, (t / 3600) % 24,
                                  (t / 60) % 60, t % 60));
        x.ids.push(uuid(i as u64));
    }
    let k = n / 10;
    let mut used = vec![false; n];
    while x.folder_ids.len() < k {
        let f = (xs(&mut s) % n as u64) as usize;
        if !used[f] {
            used[f] = true;
            x.folder_ids.push(x.ids[f].clone());
        }
    }
    x
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn sum(v: &[usize]) -> u64 {
    v.iter().enumerate().map(|(p, &i)| (p as u64 + 1) * (i as u64 + 1)).fold(0u64, u64::wrapping_add)
}

macro_rules! plan_sum {
    ($m:ident, $r:expr) => {
        match $r {
            $m::Reorder::Planned(order, changed) => sum(&order).wrapping_add(sum(&changed)),
            _ => panic!("perf input is always planned"),
        }
    };
}

// `which` is "both" for timing, or one lane ("hand" / "pruv") for a max-RSS process.
fn perf(rounds: usize, n: usize, which: &str) {
    let x = folders(n);
    // the inputs are built once, outside the timed loops, only for the lanes that run
    let hf = if which != "pruv" { folders_of!(hand, x) } else { Vec::new() };
    let sf = if which != "hand" { folders_of!(sol, x) } else { Vec::new() };
    let (xp, hf, sf) = (&x, &hf, &sf);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("sorted_hand", Box::new(move || sum(&hand::sorted_folders(black_box(hf))))),
        ("sorted_pruv", Box::new(move || sum(&sol::sorted_folders(black_box(sf))))),
        ("plan_hand", Box::new(move || plan_sum!(hand, hand::reorder_plan(black_box(hf), black_box(&xp.folder_ids))))),
        ("plan_pruv", Box::new(move || plan_sum!(sol, sol::reorder_plan(black_box(sf), black_box(&xp.folder_ids))))),
    ];
    if which != "both" {
        for (name, f) in &lanes {
            if name.ends_with(which) { black_box(f()); }
        }
        println!("{}", max_rss_bytes());
        return;
    }
    // hand and Pruv of a cell alternate round by round, the first one flipping each round: run back to back, the lane
    // that ran second was 2-3x slower whichever code it was (allocator / cache state after the first lane's rounds).
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut check = [0u64, 0u64];
        for (k, (_, f)) in pair.iter().enumerate() { check[k] = black_box(f()); }
        for r in 0..rounds {
            for s in 0..2 {
                let k = (r + s) % 2;
                let t = Instant::now();
                check[k] = black_box((pair[k].1)());
                times[k].push(t.elapsed().as_nanos());
            }
        }
        for k in 0..2 {
            // memory of one pass: allocation count and peak heap above the starting level
            let live = LIVE.load(Ordering::Relaxed);
            PEAK.store(live, Ordering::Relaxed);
            let before = ALLOCS.load(Ordering::Relaxed);
            black_box((pair[k].1)());
            let allocs = ALLOCS.load(Ordering::Relaxed) - before;
            let peak = PEAK.load(Ordering::Relaxed) - live;
            let m = median(std::mem::take(&mut times[k]));
            println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"peak\":{peak},\"check\":{}}}",
                pair[k].0, m as f64 / n as f64, check[k]);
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), "both"),
        "rss" => perf(1, args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | rss <n> hand|pruv"),
    }
}
