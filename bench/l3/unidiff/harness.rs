#![allow(dead_code, unused_imports)]
// LMAP-ACI harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M bytes> <L bytes>` times
// both lanes, alternating; `rss <cell> <lane> <rounds> <M bytes> <L bytes>` runs one lane alone for max RSS. The
// compiled Pruv module is @SOL@, the hand Rust @HAND@. Texts are hex UTF-8 (`-` is the empty text); a list is `-`
// (none) or `k<hex>` items joined by `,`. One harness serves both back ends: a String result is read through
// `.as_str()` (String on rs/rust, PruvText on rs/llvm). Packets live only here.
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
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn list(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}

// `<path hex>:<kind>:<added>:<removed>`
fn hand_rows(v: &[hand::FileChange]) -> String {
    v.iter().map(|c| {
        let k = match c.kind {
            hand::Kind::Modified => "modified", hand::Kind::Added => "added",
            hand::Kind::Deleted => "deleted", hand::Kind::Renamed => "renamed",
        };
        format!("{}:{k}:{}:{}", hx(&c.path), c.added, c.removed)
    }).collect::<Vec<_>>().join(",")
}
fn sol_rows(v: &[sol::FileChange]) -> String {
    v.iter().map(|c| {
        let k = match c.kind {
            sol::Kind::Modified => "modified", sol::Kind::Added => "added",
            sol::Kind::Deleted => "deleted", sol::Kind::Renamed => "renamed",
        };
        format!("{}:{k}:{}:{}", hx(&c.path), c.added, c.removed)
    }).collect::<Vec<_>>().join(",")
}

// The changes a W case passes in (judge.mjs builds the same): kind by position, added i, removed 2i.
fn hand_changes(paths: &[String]) -> Vec<hand::FileChange> {
    paths.iter().enumerate().map(|(i, p)| hand::FileChange {
        path: p.clone(),
        kind: [hand::Kind::Modified, hand::Kind::Added, hand::Kind::Deleted, hand::Kind::Renamed][i % 4],
        added: i, removed: 2 * i,
    }).collect()
}
fn sol_changes(paths: &[String]) -> Vec<sol::FileChange> {
    paths.iter().enumerate().map(|(i, p)| sol::FileChange {
        path: p.clone(),
        kind: match i % 4 {
            0 => sol::Kind::Modified, 1 => sol::Kind::Added, 2 => sol::Kind::Deleted, _ => sol::Kind::Renamed,
        },
        added: i, removed: 2 * i,
    }).collect()
}

// S limit hex             summarizeDiff(text, limit): C<rows ,>|D<dropped>
// X - hex                 stripPrefix(text): S<hex>
// W paths patched roots   withPatchPaths: W<rows ,>
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "S" => {
            let (d, l) = (unhex(w[2]), w[1].parse::<i64>().unwrap());
            let h = hand::summarize_diff(&d, l);
            let s = sol::summarize_diff(&d, l);
            (format!("C{}|D{}", hand_rows(&h.changes), h.dropped), format!("C{}|D{}", sol_rows(&s.changes), s.dropped))
        }
        "X" => {
            let t = unhex(w[2]);
            ("S".to_string() + &hx(hand::strip_prefix(&t).as_str()), "S".to_string() + &hx(sol::strip_prefix(&t).as_str()))
        }
        "W" => {
            let (paths, patched, roots) = (list(w[1]), list(w[2]), list(w[3]));
            let h = hand::with_patch_paths(&hand_changes(&paths), &patched, &roots);
            let s = sol::with_patch_paths(&sol_changes(&paths), &patched, &roots);
            ("W".to_string() + &hand_rows(&h), "W".to_string() + &sol_rows(&s))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// A git diff of about `bytes` bytes over `files` files (each file has at least one hunk): header, ---/+++ pair, hunks of context / + / - lines.
fn diff_text(bytes: usize, files: usize) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut out = String::with_capacity(bytes + 4096);
    for f in 0..files {
        let path = format!("src/module{}/part{}/file_{f}.rs", f % 37, f % 11);
        out.push_str(&format!("diff --git a/{path} b/{path}\nindex 1234567..89abcde 100644\n--- a/{path}\n+++ b/{path}\n"));
        // up to this file's share of `bytes` (cumulative, so the total overshoots by at most one hunk)
        while out.len() < (f + 1) * bytes / files.max(1) {
            let (mut old, mut new) = (0, 0);
            let mut body = String::new();
            for _ in 0..(4 + xs(&mut s) % 12) {
                match xs(&mut s) % 4 {
                    0 => { body.push_str("+    let added_value = compute(input, 42);\n"); new += 1; }
                    1 => { body.push_str("-    let removed_value = old_compute(input);\n"); old += 1; }
                    _ => { body.push_str("     context line that stays the same here;\n"); old += 1; new += 1; }
                }
            }
            out.push_str(&format!("@@ -{},{old} +{},{new} @@ fn body()\n", 10 + xs(&mut s) % 900, 10 + xs(&mut s) % 900));
            out.push_str(&body);
        }
    }
    out
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// One timed call: (ns, check, allocations, peak heap bytes above what was live before the call).
fn timed(f: &dyn Fn() -> u64) -> (u128, u64, u64, u64) {
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let t = Instant::now();
    let sum = black_box(f());
    let ns = t.elapsed().as_nanos();
    (ns, sum, ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base)
}

// hand and Pruv alternate round by round; `only` runs one lane alone (max RSS).
fn run_cell(cell: &str, rounds: usize, only: Option<&str>, hand: &dyn Fn() -> u64, pruv: &dyn Fn() -> u64) {
    let lanes: [(&str, &dyn Fn() -> u64); 2] = [("hand", hand), ("pruv", pruv)];
    let mut times = [Vec::new(), Vec::new()];
    let mut last = [(0, 0, 0), (0, 0, 0)];
    for r in 0..rounds + 1 {
        for i in 0..2 {
            let i = (i + r) % 2;
            if only.map_or(false, |o| o != lanes[i].0) { continue; }
            let (ns, sum, allocs, peak) = timed(lanes[i].1);
            if r > 0 { times[i].push(ns); }
            last[i] = (sum, allocs, peak);
        }
    }
    for i in 0..2 {
        if only.map_or(false, |o| o != lanes[i].0) { continue; }
        let (sum, allocs, peak) = last[i];
        println!("{{\"cell\":\"{cell}\",\"lane\":\"{}\",\"median_ns\":{},\"allocs\":{allocs},\"peak\":{peak},\"check\":{sum}}}",
            lanes[i].0, median(times[i].clone()));
    }
}

fn perf(rounds: usize, m: usize, l: usize, cell_only: Option<&str>, lane_only: Option<&str>) {
    // L1: the L bytes over 100 files, to show the many-files share of L
    for (cell, bytes, files) in [("M", m, 100), ("L", l, 5000), ("L1", l, 100)] {
        if cell_only.map_or(false, |c| c != cell) { continue; }
        let d = diff_text(bytes, files);
        run_cell(cell, rounds, lane_only,
            &|| { let s = hand::summarize_diff(black_box(&d), 100000); s.changes.iter().map(|c| (c.path.len() + c.added + 3 * c.removed) as u64).sum::<u64>() + s.dropped as u64 },
            &|| { let s = sol::summarize_diff(black_box(&d), 100000); s.changes.iter().map(|c| (c.path.len() + c.added + 3 * c.removed) as u64).sum::<u64>() + s.dropped as u64 });
    }
    // withPatchPaths over n diff paths and the n absolute patch paths (shuffled, a few duplicates).
    for (cell, n) in [("WM", 100usize), ("WL", 1000)] {
        if cell_only.map_or(false, |c| c != cell) { continue; }
        let mut s: u64 = 0x2545F4914F6CDD1D;
        let paths: Vec<String> = (0..n).map(|f| format!("src/m{}/file_{f}.rs", f % 7)).collect();
        let mut patched: Vec<String> = paths.iter().map(|p| format!("/home/u/repo/{p}")).collect();
        for k in (1..n).rev() { let j = (xs(&mut s) % (k as u64 + 1)) as usize; patched.swap(k, j); }
        for k in 0..n / 10 { let p = patched[k].clone(); patched.push(p); }
        let roots = vec!["/home/u/repo".to_string()];
        let hc = hand_changes(&paths);
        let sc = sol_changes(&paths);
        run_cell(cell, rounds, lane_only,
            &|| hand::with_patch_paths(black_box(&hc), &patched, &roots).iter().map(|c| (c.path.len() + c.added) as u64).sum(),
            &|| sol::with_patch_paths(black_box(&sc), &patched, &roots).iter().map(|c| (c.path.len() + c.added) as u64).sum());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let num = |i: usize| -> usize { args[i].parse().unwrap() };
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(num(2), num(3), num(4), None, None),
        "rss" => perf(num(4), num(5), num(6), Some(&args[2]), Some(&args[3])),
        _ => panic!("usage: cases <file> | perf <rounds> <M> <L> | rss <cell> <lane> <rounds> <M> <L>"),
    }
}
