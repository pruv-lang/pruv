#![allow(dead_code, unused_imports)]
// LMAP-AO harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M bytes> <L bytes>` times
// both lanes. The compiled Pruv module is @SOL@, the hand Rust @HAND@. Texts are hex UTF-8 (`-` is the empty text); a
// list is `-` (none) or `k<hex>` items joined by `,`. A Pruv String result is read through @SB@: `.as_bytes()` on
// rs/rust, `.as_slice()` of the PruvOwned<u8> an rs/llvm entry returns; a Vec<i64> result through `.as_slice()` on
// both. with_patch_paths is built only with `--cfg wp`: on rs/llvm its three Vec<String> params are refused
// (LMAPAJ-G1), so that lane prints `wait` for W cases.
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
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn list(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn words(v: &[String]) -> String { v.iter().map(|w| hx(w.as_bytes())).collect::<Vec<_>>().join(",") }
fn nums(v: &[i64]) -> String { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

fn hand_summary(d: &str, l: i64) -> String {
    format!("P{}|K{}|A{}|R{}|D{}", words(&hand::summarize_diff_paths(d, l)), nums(&hand::summarize_diff_kinds(d, l)),
        nums(&hand::summarize_diff_added(d, l)), nums(&hand::summarize_diff_removed(d, l)), hand::summarize_diff_dropped(d, l))
}
fn sol_summary(d: &str, l: i64) -> String {
    format!("P{}|K{}|A{}|R{}|D{}", words(&sol::summarize_diff_paths(d, l)), nums(sol::summarize_diff_kinds(d, l).as_slice()),
        nums(sol::summarize_diff_added(d, l).as_slice()), nums(sol::summarize_diff_removed(d, l).as_slice()),
        sol::summarize_diff_dropped(d, l))
}

#[cfg(wp)]
fn patch(p: &Vec<String>, q: &Vec<String>, r: &Vec<String>) -> (String, String) {
    ("W".to_string() + &words(&hand::with_patch_paths(p, q, r)), "W".to_string() + &words(&sol::with_patch_paths(p, q, r)))
}
#[cfg(not(wp))]
fn patch(_: &Vec<String>, _: &Vec<String>, _: &Vec<String>) -> (String, String) { ("wait".into(), "wait".into()) }

// S limit hex       summarizeDiff(text, limit): P<paths>|K<kinds>|A<added>|R<removed>|D<dropped>
// X - hex           stripPrefix(text): S<hex>
// W paths patched roots   withPatchPaths: W<paths>
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "S" => {
            let (d, l) = (unhex(w[2]), w[1].parse::<i64>().unwrap());
            (hand_summary(&d, l), sol_summary(&d, l))
        }
        "X" => {
            let t = unhex(w[2]);
            ("S".to_string() + &hx(hand::strip_prefix(&t).as_bytes()), "S".to_string() + &hx(sol::strip_prefix(&t)@SB@))
        }
        "W" => patch(&list(w[1]), &list(w[2]), &list(w[3])),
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

fn perf(rounds: usize, cells: &[(&str, usize, usize)]) {
    for &(cell, bytes, files) in cells {
        let d = diff_text(bytes, files);
        let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
            ("paths_hand", Box::new(|| hand::summarize_diff_paths(black_box(&d), 100000).iter().map(|p| p.len() as u64).sum())),
            ("paths_pruv", Box::new(|| sol::summarize_diff_paths(black_box(&d), 100000).iter().map(|p| p.len() as u64).sum())),
            ("added_hand", Box::new(|| hand::summarize_diff_added(black_box(&d), 100000).iter().map(|&x| x as u64).sum())),
            ("added_pruv", Box::new(|| sol::summarize_diff_added(black_box(&d), 100000).as_slice().iter().map(|&x| x as u64).sum())),
        ];
        run_lanes(cell, d.len(), files, rounds, &lanes);
    }
    wp_perf(rounds);
}

fn run_lanes(cell: &str, bytes: usize, files: usize, rounds: usize, lanes: &[(&str, Box<dyn Fn() -> u64 + '_>)]) {
    for (name, f) in lanes.iter() {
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
        println!("{{\"cell\":\"{cell}\",\"lane\":\"{name}\",\"bytes\":{bytes},\"files\":{files},\"median_ns\":{},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            median(times));
    }
}

// withPatchPaths over n diff paths and the n absolute patch paths (shuffled, a few duplicates); rs/rust only.
#[cfg(wp)]
fn wp_perf(rounds: usize) {
    for (cell, n) in [("WM", 100usize), ("WL", 1000)] {
        let mut s: u64 = 0x2545F4914F6CDD1D;
        let paths: Vec<String> = (0..n).map(|f| format!("src/m{}/file_{f}.rs", f % 7)).collect();
        let mut patched: Vec<String> = paths.iter().map(|p| format!("/home/u/repo/{p}")).collect();
        for k in (1..n).rev() { let j = (xs(&mut s) % (k as u64 + 1)) as usize; patched.swap(k, j); }
        for k in 0..n / 10 { let p = patched[k].clone(); patched.push(p); }
        let roots = vec!["/home/u/repo".to_string()];
        let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
            ("patch_hand", Box::new(|| hand::with_patch_paths(black_box(&paths), &patched, &roots).iter().map(|p| p.len() as u64).sum())),
            ("patch_pruv", Box::new(|| sol::with_patch_paths(black_box(&paths), &patched, &roots).iter().map(|p| p.len() as u64).sum())),
        ];
        run_lanes(cell, 0, n, rounds, &lanes);
    }
}
#[cfg(not(wp))]
fn wp_perf(_: usize) {}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => {
            let m: usize = args[3].parse().unwrap();
            let l: usize = args[4].parse().unwrap();
            // L1: the L bytes over 100 files, to show the O(files^2) merge share of L
            perf(args[2].parse().unwrap(), &[("M", m, 100), ("L", l, 5000), ("L1", l, 100)]);
        }
        _ => panic!("usage: cases <file> | perf <rounds> <M bytes> <L bytes>"),
    }
}
