#![allow(dead_code, unused_imports)]
// LMAP-UJ harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. A tree is a post-order token list after the case's `T`:
//   l:x<hex of the pane id>        a leaf
//   h:<16 hex digits> / v:<..>      a split with the f64 bits of sizeA (pops b then a)
// so the harness arena is the host's own post-order arena (children before parents, the root last). A tree result is
// printed in the same tokens by walking the result from its last node; a result arena that is not exactly that tree
// (unreachable nodes, root not last) prints `!shape`. Floats are f64 bits in 16 hex digits; texts are `x<hex of UTF-8>`.
//   LV T            leaves                     -> P<hex,hex..>|P_
//   CS <f>          clampSizeA                 -> F<bits>
//   NP <path> T     getNodeAtPath (path ab..)  -> N | tokens of the node
//   PL x<id> T      pathToLeaf                 -> N | Q<path>|Q_
//   SS <path> <f> T setSizeAtPath              -> tokens
//   SL x<id> <h|v> x<new> T   splitLeaf        -> tokens
//   RL x<id> T      removeLeaf                 -> tokens
//   SF x<id> T      siblingFirstLeaf           -> N | S<hex>
//   SW x<a> x<b> T  swapLeaves                 -> tokens
//   CR <h|v> <ratio> <total> <divider> <minA|-> <minB|->   clampRatioMinPx -> F<bits>
//   SZ T            splitSizes                 -> Z<bits,bits..>|Z_
//   WS <bits,..|_> T  withSplitSizes           -> N | tokens
//   RN x<from> x<to> T  renameLeaf             -> tokens
//   ML x<src> x<tgt> <l|r|t|b> T   moveLeaf    -> tokens
//   RW <gap> T / RH <gap> T   treeRequiredWidth / Height -> F<bits>
//   EQ <0|1> <w> <h> <gap> T   equalizeSizes (0 = no box) -> tokens
//   GT x<new> <w> <h> <gap> T  growTree        -> N | tokens
//   LF <w> <h> <gap> T         leavesFitBox    -> T | F
//   DF x<src> x<tgt> <l|r|t|b> <0|1> <w> <h> <gap> T   dockFits (0 = no box) -> T | F
//   DN x<tgt> <l|r|t|b> <w> <h> <gap> x<temp> T   dockNewFits -> T | F
//   BP <path> <w> <h> <gap> T  boxAtPath       -> N | B<bits>,<bits>
//   FP T            treeFingerprint            -> S<hex>
//   LR x<text>      layoutRev (the JSON text is the host's)  -> S<hex>
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static METER: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let p = System.realloc(ptr, layout, new_size);
        if !p.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if new_size >= layout.size() {
                let live = LIVE.fetch_add(new_size - layout.size(), Relaxed) + new_size - layout.size();
                PEAK.fetch_max(live, Relaxed);
            } else {
                LIVE.fetch_sub(layout.size() - new_size, Relaxed);
            }
        }
        p
    }
}

fn unhex(w: &str) -> String {
    assert!(w.starts_with('x'), "{w}");
    let h = &w[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn f(w: &str) -> f64 { f64::from_bits(u64::from_str_radix(w, 16).unwrap()) }
fn bits(x: f64) -> String { format!("{:016x}", x.to_bits()) }
fn optf(w: &str) -> Option<f64> { if w == "-" { None } else { Some(f(w)) } }
fn tf(b: bool) -> String { (if b { "T" } else { "F" }).into() }
fn path_of(w: &str) -> Vec<bool> { if w == "_" { Vec::new() } else { w.chars().map(|c| c == 'b').collect() } }
fn path_str(p: &[bool]) -> String { if p.is_empty() { "_".into() } else { p.iter().map(|&b| if b { 'b' } else { 'a' }).collect() } }

// Neutral post-order tree: (pane or None for a split, horizontal, a, b, size_a).
struct Tok { pane: Option<String>, h: bool, a: usize, b: usize, size_a: f64 }
fn parse_tree(w: &[&str]) -> Vec<Tok> {
    let mut toks = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for t in w {
        if let Some(h) = t.strip_prefix("l:") {
            toks.push(Tok { pane: Some(unhex(h)), h: true, a: 0, b: 0, size_a: 0.0 });
        } else {
            let (d, rest) = t.split_at(2);
            let b = stack.pop().unwrap();
            let a = stack.pop().unwrap();
            toks.push(Tok { pane: None, h: d == "h:", a, b, size_a: f(rest) });
        }
        stack.push(toks.len() - 1);
    }
    toks
}
fn edge_w(w: &str) -> char { w.chars().next().unwrap() }
fn dir_w(w: &str) -> bool { w == "h" }

macro_rules! lane {
    ($m:ident, $case:ident, $ser:ident, $mk:ident, $dir:ident, $edge:ident) => {
        pub fn $mk(toks: &[Tok]) -> Vec<$m::PNode> {
            toks.iter().map(|t| match &t.pane {
                Some(p) => $m::PNode { kind: $m::Kind::Leaf, pane: p.clone(), dir: $m::Dir::H, a: 0, b: 0, size_a: 0.0 },
                None => $m::PNode { kind: $m::Kind::Split, pane: String::new(), dir: if t.h { $m::Dir::H } else { $m::Dir::V }, a: t.a, b: t.b, size_a: t.size_a },
            }).collect()
        }
        fn $dir(h: bool) -> $m::Dir { if h { $m::Dir::H } else { $m::Dir::V } }
        fn $edge(c: char) -> $m::Edge { match c { 'l' => $m::Edge::Left, 'r' => $m::Edge::Right, 't' => $m::Edge::Top, _ => $m::Edge::Bottom } }
        // post-order tokens of the subtree at `node`; the arena must hold nothing else when `whole` is set
        fn ser_into(nodes: &[$m::PNode], node: usize, out: &mut Vec<String>) {
            let n = &nodes[node];
            if n.kind == $m::Kind::Leaf { out.push(format!("l:x{}", hex(&n.pane))); return; }
            ser_into(nodes, n.a, out);
            ser_into(nodes, n.b, out);
            out.push(format!("{}:{}", if n.dir == $m::Dir::H { "h" } else { "v" }, bits(n.size_a)));
        }
        fn $ser(nodes: &[$m::PNode], whole: bool) -> String {
            if nodes.is_empty() { return "!empty".into(); }
            let mut out = Vec::new();
            ser_into(nodes, nodes.len() - 1, &mut out);
            if whole && out.len() != nodes.len() { return "!shape".into(); }
            out.join(" ")
        }
        pub fn $case(w: &[&str]) -> String {
            let t = w.iter().position(|&x| x == "T");
            let nodes = |w: &[&str]| -> Vec<$m::PNode> { $mk(&parse_tree(&w[t.unwrap() + 1..])) };
            let root = |ns: &Vec<$m::PNode>| ns.len().wrapping_sub(1);
            match w[0] {
                "LV" => { let ns = nodes(w); let r = $m::leaves(&ns, root(&ns)); if r.is_empty() { "P_".into() } else { format!("P{}", r.iter().map(|s| format!("x{}", hex(s))).collect::<Vec<_>>().join(",")) } }
                "CS" => format!("F{}", bits($m::clamp_size_a(f(w[1])))),
                "NP" => { let ns = nodes(w); match $m::node_at_path(&ns, root(&ns), &path_of(w[1])) { None => "N".into(), Some(i) => { let mut o = Vec::new(); ser_into(&ns, i, &mut o); o.join(" ") } } }
                "PL" => { let ns = nodes(w); let r = $m::path_to_leaf(&ns, root(&ns), &unhex(w[1])); if r.found { format!("Q{}", path_str(&r.path)) } else { "N".into() } }
                "SS" => { let ns = nodes(w); $ser(&$m::set_size_at_path(&ns, root(&ns), &path_of(w[1]), f(w[2])), true) }
                "SL" => { let ns = nodes(w); $ser(&$m::split_leaf(&ns, root(&ns), &unhex(w[1]), $dir(dir_w(w[2])), &unhex(w[3])), true) }
                "RL" => { let ns = nodes(w); $ser(&$m::remove_leaf(&ns, root(&ns), &unhex(w[1])), true) }
                "SF" => { let ns = nodes(w); match $m::sibling_first_leaf(&ns, root(&ns), &unhex(w[1])) { None => "N".into(), Some(s) => format!("S{}", hex(&s)) } }
                "SW" => { let ns = nodes(w); $ser(&$m::swap_leaves(&ns, root(&ns), &unhex(w[1]), &unhex(w[2])), true) }
                "CR" => format!("F{}", bits($m::clamp_ratio_min_px($dir(dir_w(w[1])), f(w[2]), f(w[3]), f(w[4]), optf(w[5]), optf(w[6])))),
                "SZ" => { let ns = nodes(w); let r = $m::split_sizes(&ns, root(&ns)); if r.is_empty() { "Z_".into() } else { format!("Z{}", r.iter().map(|&x| bits(x)).collect::<Vec<_>>().join(",")) } }
                "WS" => {
                    let ns = nodes(w);
                    let sizes: Vec<f64> = if w[1] == "_" { Vec::new() } else { w[1].split(',').map(f).collect() };
                    if !$m::with_split_sizes_ok(&ns, root(&ns), &sizes) { "N".into() } else { $ser(&$m::with_split_sizes(&ns, root(&ns), &sizes), true) }
                }
                "RN" => { let ns = nodes(w); $ser(&$m::rename_leaf(&ns, root(&ns), &unhex(w[1]), &unhex(w[2])), true) }
                "ML" => { let ns = nodes(w); $ser(&$m::move_leaf(&ns, root(&ns), &unhex(w[1]), &unhex(w[2]), $edge(edge_w(w[3]))), true) }
                "RW" => { let ns = nodes(w); format!("F{}", bits($m::tree_required_width(&ns, root(&ns), f(w[1])))) }
                "RH" => { let ns = nodes(w); format!("F{}", bits($m::tree_required_height(&ns, root(&ns), f(w[1])))) }
                "EQ" => { let ns = nodes(w); $ser(&$m::equalize_sizes(&ns, root(&ns), w[1] == "1", f(w[2]), f(w[3]), f(w[4])), true) }
                "GT" => {
                    let ns = nodes(w);
                    let r = $m::grow_tree(&ns, root(&ns), &unhex(w[1]), f(w[2]), f(w[3]), f(w[4]));
                    if r.is_empty() { "N".into() } else { $ser(&r, true) }
                }
                "LF" => { let ns = nodes(w); tf($m::leaves_fit_box(&ns, root(&ns), f(w[1]), f(w[2]), f(w[3]))) }
                "DF" => { let ns = nodes(w); tf($m::dock_fits(&ns, root(&ns), &unhex(w[1]), &unhex(w[2]), $edge(edge_w(w[3])), w[4] == "1", f(w[5]), f(w[6]), f(w[7]))) }
                "DN" => { let ns = nodes(w); tf($m::dock_new_fits(&ns, root(&ns), &unhex(w[1]), $edge(edge_w(w[2])), f(w[3]), f(w[4]), f(w[5]), &unhex(w[6]))) }
                "BP" => { let ns = nodes(w); match $m::box_at_path(&ns, root(&ns), &path_of(w[1]), f(w[2]), f(w[3]), f(w[4])) { None => "N".into(), Some(s) => format!("B{},{}", bits(s.width), bits(s.height)) } }
                "FP" => { let ns = nodes(w); format!("S{}", hex(&$m::tree_fingerprint(&ns, root(&ns)))) }
                "LR" => format!("S{}", hex(&$m::layout_rev(&unhex(w[1])))),
                k => panic!("case kind {k}"),
            }
        }
    };
}

mod hl { use super::*; lane!(hand, case, ser, mk, dir, edge); }
mod sl { use super::*; lane!(sol, case, ser, mk, dir, edge); }

// ---------------------------------------------------------------- perf (smoke): one random binary tree of n leaves
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }

// Post-order tokens of a random tree: leaves p0.. with 1-6 char ids, random directions, sizeA 0.1..0.9.
fn build_tree(s: &mut u64, n: usize) -> Vec<Tok> {
    let mut toks: Vec<Tok> = Vec::new();
    fn go(s: &mut u64, n: usize, toks: &mut Vec<Tok>, next: &mut usize) -> usize {
        if n == 1 {
            toks.push(Tok { pane: Some(format!("p{}", *next)), h: true, a: 0, b: 0, size_a: 0.0 });
            *next += 1;
            return toks.len() - 1;
        }
        let left = 1 + pick(s, n - 1);
        let a = go(s, left, toks, next);
        let b = go(s, n - left, toks, next);
        let size_a = 0.1 + (pick(s, 80) as f64) / 100.0;
        toks.push(Tok { pane: None, h: pick(s, 2) == 0, a, b, size_a });
        toks.len() - 1
    }
    let mut next = 0;
    go(s, n, &mut toks, &mut next);
    toks
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time(name: &str, n: usize, rounds: usize, f: &dyn Fn() -> u64) {
    black_box(f());
    let mut times = Vec::new();
    let (mut allocs, mut peak) = (0, 0);
    let mut sum = 0;
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        PEAK.store(base, Relaxed);
        let a0 = ALLOCS.load(Relaxed);
        let t0 = Instant::now();
        sum = black_box(f());
        times.push(t0.elapsed().as_nanos());
        allocs = ALLOCS.load(Relaxed) - a0;
        peak = PEAK.load(Relaxed) - base;
    }
    let m = median(times);
    println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"peak_bytes\":{peak},\"check\":{sum}}}");
}

macro_rules! perf_lane {
    ($m:ident, $mk:ident, $tag:expr, $rounds:expr, $n:expr, $toks:expr) => {{
        let nodes = $mk($toks);
        let root = nodes.len() - 1;
        let reps = (200_000 / $n).max(1);
        let path: Vec<bool> = vec![true, false, true, true, false];
        let sizes: Vec<f64> = $m::split_sizes(&nodes, root);
        let sum_f = |r: f64| (r * 1000.0) as u64;
        time(&format!("equalize_{}", $tag), $n, $rounds, &|| (0..reps).map(|_| $m::equalize_sizes(black_box(&nodes), root, true, 40000.0, 30000.0, 1.0).len() as u64).sum());
        time(&format!("fingerprint_{}", $tag), $n, $rounds, &|| (0..reps).map(|_| $m::tree_fingerprint(black_box(&nodes), root).len() as u64).sum());
        time(&format!("fitbox_{}", $tag), $n, $rounds, &|| (0..reps).map(|_| $m::leaves_fit_box(black_box(&nodes), root, 40000.0, 30000.0, 1.0) as u64).sum());
        time(&format!("setsize_{}", $tag), $n, $rounds, &|| (0..reps).map(|k| $m::set_size_at_path(black_box(&nodes), root, &path, 0.2 + (k % 5) as f64 / 10.0).len() as u64).sum());
        time(&format!("remove_{}", $tag), $n, $rounds, &|| (0..reps).map(|_| $m::remove_leaf(black_box(&nodes), root, "p1").len() as u64).sum());
        time(&format!("sizes_{}", $tag), $n, $rounds, &|| (0..reps).map(|_| $m::with_split_sizes(black_box(&nodes), root, &sizes).len() as u64 + $m::split_sizes(&nodes, root).len() as u64).sum());
        time(&format!("required_{}", $tag), $n, $rounds, &|| (0..reps).map(|_| sum_f($m::tree_required_width(black_box(&nodes), root, 1.0) + $m::tree_required_height(&nodes, root, 1.0))).sum());
        let small = $mk($toks);
        let _ = small;
    }};
}

fn perf(rounds: usize, n: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let toks = build_tree(&mut s, n);
    perf_lane!(hand, hl_mk, "hand", rounds, n, &toks);
    perf_lane!(sol, sl_mk, "pruv", rounds, n, &toks);
    // growTree runs on a short list of lines (it is quadratic in the leaf count): 30 leaves
    let mut s2: u64 = 0x1234567;
    let small = build_tree(&mut s2, 30);
    let hn = hl_mk(&small);
    let sn = sl_mk(&small);
    let reps = (20_000 / n).max(2);
    time("grow_hand", n, rounds, &|| (0..reps).map(|k| hand::grow_tree(black_box(&hn), hn.len() - 1, &format!("n{k}"), 12000.0, 9000.0, 1.0).len() as u64).sum());
    time("grow_pruv", n, rounds, &|| (0..reps).map(|k| sol::grow_tree(black_box(&sn), sn.len() - 1, &format!("n{k}"), 12000.0, 9000.0, 1.0).len() as u64).sum());
}
fn hl_mk(t: &[Tok]) -> Vec<hand::PNode> { hl::mk(t) }
fn sl_mk(t: &[Tok]) -> Vec<sol::PNode> { sl::mk(t) }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                let w: Vec<&str> = line.split(' ').collect();
                println!("{}|{}", hl::case(&w), sl::case(&w));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
