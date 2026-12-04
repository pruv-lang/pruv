#![allow(dead_code, unused_imports, unused_mut)]
// LMAP-ET harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes on rename_code
// (L 100,000 names), project_name (L 100,000 paths) and ensure_pick (M 1,000 calls over 200 projects) over seeded inputs.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. `Vec<i64>` / `String` results are a `Vec` /
// `String` on rs/rust and a `PruvOwned` on rs/llvm, so run.py fills the OUTIMPL slot with the llvm impls.
// The glue per case is the host side of README "Host": trim view, refusal letters, people refs back to ids.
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

trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String {
    if b.is_empty() { return "-".into(); }
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn list(v: Vec<String>) -> String { if v.is_empty() { "_".into() } else { v.join(",") } }

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn ints(&mut self) -> Vec<i64> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(|v| v.parse().unwrap()).collect() } }
    fn texts(&mut self) -> Vec<String> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(unhex).collect() } }
}

// One case on one lane. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "R" => {
                let input = t.text();
                let current = t.text();
                let reserved = t.flag();
                let lo = $m::trim_lo(&input);
                let hi = $m::trim_hi(&input, lo);
                let name = &input[lo as usize..hi as usize];
                let code = $m::rename_code(name, &current, reserved);
                if code == 0 { format!("0:{}", hex(name.as_bytes())) } else { code.to_string() }
            }
            "T" => {
                let from_base = t.text();
                let raw = t.text();
                let reserved = t.flag();
                let lo = $m::trim_lo(&raw);
                let hi = $m::trim_hi(&raw, lo);
                let code = $m::rename_code(&raw[lo as usize..hi as usize], &from_base, reserved);
                let (real, hw, hd, ind) = (t.flag(), t.flag(), t.flag(), t.flag());
                let ids = t.texts();
                let id = t.text();
                let (contains, other) = (t.ints(), t.ints());
                let (to_exists, broad) = (t.flag(), t.flag());
                $m::rename_target_code(code, real, hw, hd, ind, &ids, &id, &contains, &other, to_exists, broad).to_string()
            }
            "P" => { let path = t.text(); hex($m::project_name(&path).text()) }
            "O" => {
                let (ws, abs, inw) = (t.flag(), t.flag(), t.flag());
                let (pw, hw) = (t.ints(), t.ints());
                $m::outside_pick(ws, abs, inw, &pw, &hw).to_string()
            }
            "A" => {
                let paths = t.texts();
                let path = t.text();
                let (count, max) = (t.int(), t.int());
                if $m::add_code(&paths, &path) == 1 { "a".into() }
                else if $m::limit_ok(count, max) { "r".into() } else { "l".into() }
            }
            "E" => {
                let paths = t.texts();
                let within = t.ints();
                let path = t.text();
                let (count, max) = (t.int(), t.int());
                let k = $m::ensure_pick(&paths, &within, &path);
                if k >= 0 { k.to_string() } else if $m::limit_ok(count, max) { "r".into() } else { "l".into() }
            }
            "D" => {
                let found = t.flag();
                let has_project = t.ints();
                let project_ids = t.texts();
                let project_id = t.text();
                let temporary = t.ints();
                let has_run_as = t.ints();
                let persons = t.texts();
                let active = t.ints();
                let home = t.texts();
                let v = $m::remove_plan(found, &has_project, &project_ids, &project_id, &temporary, &has_run_as, &persons,
                    &active, &home);
                let v = v.ints();
                if v == [-1] { "nf".to_string() } else {
                    let n = has_project.len();
                    let flags: Vec<String> = v[..n].iter().map(|f| f.to_string()).collect();
                    let people: Vec<String> = v[n..].iter().map(|&r| {
                        let r = r as usize;
                        hex(if r < n { persons[r].as_bytes() } else { home[r - n].as_bytes() })
                    }).collect();
                    format!("{}|{}", list(flags), list(people))
                }
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
struct Rng(u64);
impl Rng { fn next(&mut self, n: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % n } }

const PIECES: [&str; 8] = ["a", "b", "Z", "é", "한", "-", " ", "\u{1F600}"];
fn names(n: usize, seed: u64) -> Vec<String> {
    let mut r = Rng(seed);
    (0..n).map(|_| {
        let want = 1 + r.next(255) as usize;
        let mut s = String::new();
        loop {
            let p = PIECES[r.next(8) as usize];
            if s.len() + p.len() > want { break; }
            s.push_str(p);
        }
        if s.is_empty() { s.push('a'); }
        s
    }).collect()
}
fn paths(n: usize, seed: u64) -> Vec<String> {
    names(n, seed).into_iter().enumerate().map(|(i, s)| if i % 3 == 0 { format!("/h/p/{s}") } else { format!("/h/{s}/") }).collect()
}
struct Ens { paths: Vec<String>, within: Vec<i64>, probes: Vec<String> }
fn ens_input(seed: u64) -> Ens {
    let mut r = Rng(seed);
    let paths: Vec<String> = (0..200).map(|k| format!("/Users/someone/Projects/project-{k:03}")).collect();
    let within: Vec<i64> = (0..200).map(|_| (r.next(400) == 0) as i64).collect();
    let probes: Vec<String> = (0..1000).map(|k| if k % 4 == 0 { "/Users/someone/elsewhere".to_string() }
        else { format!("/Users/someone/Projects/project-{:03}", r.next(200)) }).collect();
    Ens { paths, within, probes }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $tag:literal, $nm:expr, $ps:expr, $en:expr) => {{
        let nm: &'static Vec<String> = $nm;
        let ps: &'static Vec<String> = $ps;
        let en: &'static Ens = $en;
        let v: Vec<(String, String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("rename_code_{}", $tag), "100000".into(), 100000, Box::new(move || {
                let mut sum = 0u64;
                for s in nm.iter() { sum += $m::rename_code(black_box(s), "current-name", false) as u64; }
                sum
            })),
            (format!("project_name_{}", $tag), "100000".into(), 100000, Box::new(move || {
                let mut sum = 0u64;
                for s in ps.iter() { sum += $m::project_name(black_box(s)).text().len() as u64; }
                sum
            })),
            (format!("ensure_pick_{}", $tag), "1000".into(), 1000, Box::new(move || {
                let mut sum = 0u64;
                for p in en.probes.iter() { sum += ($m::ensure_pick(black_box(&en.paths), &en.within, p) + 1) as u64; }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize) {
    let nm: &'static Vec<String> = Box::leak(Box::new(names(100000, 7)));
    let ps: &'static Vec<String> = Box::leak(Box::new(paths(100000, 11)));
    let en: &'static Ens = Box::leak(Box::new(ens_input(13)));
    let all: Vec<_> = lanes!(hand, "hand", nm, ps, en).into_iter().zip(lanes!(sol, "pruv", nm, ps, en))
        .flat_map(|(h, p)| [h, p]).collect();
    for (name, n, calls, f) in all.iter() {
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
        println!("{{\"lane\":\"{name}\",\"n\":\"{n}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / *calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
