#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-DO harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. A case line is `C has_order order created_at ids
// folder_ids`; a list is `_` (empty) or comma-joined, texts are `x` + UTF-8 hex. The output is
// `<sorted>|<code>|<at>|<plan>|<changed>` as judge.mjs prints it. Vec<i64> results are Vec<i64> on rs/rust and
// PruvOwned<i64> on rs/llvm; both are read through `as_slice()`.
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
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn ints(w: &str) -> Vec<i64> { items(w).iter().map(|x| x.parse().unwrap()).collect() }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }
fn join(v: &[i64]) -> String { v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") }

struct In { has_order: Vec<i64>, order: Vec<i64>, created_at: Vec<String>, ids: Vec<String>, folder_ids: Vec<String> }

macro_rules! out {
    ($m:ident, $x:expr) => {{
        let x: &In = &$x;
        format!("{}|{}|{}|{}|{}",
            join($m::sorted_folders(&x.has_order, &x.order, &x.created_at, &x.ids).as_slice()),
            $m::reorder_check(&x.ids, &x.folder_ids),
            $m::reorder_bad_index(&x.ids, &x.folder_ids),
            join($m::reorder_plan(&x.has_order, &x.order, &x.created_at, &x.ids, &x.folder_ids).as_slice()),
            join($m::reorder_changed(&x.has_order, &x.order, &x.created_at, &x.ids, &x.folder_ids).as_slice()))
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    assert_eq!(w[0], "C", "bad case {line}");
    let x = In { has_order: ints(w[1]), order: ints(w[2]), created_at: texts(w[3]), ids: texts(w[4]),
                 folder_ids: texts(w[5]) };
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
    let mut x = In { has_order: vec![], order: vec![], created_at: vec![], ids: vec![], folder_ids: vec![] };
    let mut t: u64 = 1_700_000_000;
    for i in 0..n {
        let r = xs(&mut s);
        x.has_order.push((i % 2 == 0) as i64);
        x.order.push(if i % 2 == 0 { ((r >> 3) % (n as u64 / 2 + 1)) as i64 } else { 0 });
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

fn perf(rounds: usize, n: usize) {
    let x = folders(n);
    let xp = &x;
    let sum = |v: &[i64]| v.iter().enumerate().map(|(p, &i)| (p as u64 + 1) * (i as u64 + 1)).fold(0u64, u64::wrapping_add);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("sorted_hand", Box::new(move || { let x = black_box(xp);
            sum(hand::sorted_folders(&x.has_order, &x.order, &x.created_at, &x.ids).as_slice()) })),
        ("sorted_pruv", Box::new(move || { let x = black_box(xp);
            sum(sol::sorted_folders(&x.has_order, &x.order, &x.created_at, &x.ids).as_slice()) })),
        ("plan_hand", Box::new(move || { let x = black_box(xp);
            sum(hand::reorder_plan(&x.has_order, &x.order, &x.created_at, &x.ids, &x.folder_ids).as_slice()) })),
        ("plan_pruv", Box::new(move || { let x = black_box(xp);
            sum(sol::reorder_plan(&x.has_order, &x.order, &x.created_at, &x.ids, &x.folder_ids).as_slice()) })),
    ];
    // hand and Pruv of a cell alternate round by round, the first one flipping each round: run back to back, the lane
    // that ran second was 2-3x slower whichever code it was (allocator / cache state after the first lane's rounds).
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut check = [0u64, 0u64];
        for (k, (_, f)) in pair.iter().enumerate() { check[k] = black_box(f()); }
        for r in 0..rounds {
            for s in 0..2 {
                let k = (r + s) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                check[k] = black_box((pair[k].1)());
                times[k].push(t.elapsed().as_nanos());
                allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for k in 0..2 {
            let m = median(std::mem::take(&mut times[k]));
            println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{},\"check\":{}}}",
                pair[k].0, m as f64 / n as f64, allocs[k] / rounds as u64, check[k]);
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
