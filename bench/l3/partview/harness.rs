#![allow(dead_code, unused_imports)]
// LMAP-NT / LMAP-AAQ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both
// lanes alternating; `mem <cell> <lane>` prints the allocations and peak heap of one run of a lane.
// The compiled Pruv module is @SOL@, the hand Rust hand/{form,partview}.rs; both take `Vec<String>` and return std
// `Option<String>` / `Vec<bool>` / usize. The host steps (filling kept entries from rel_path, slicing the turns by the
// cut) and the case line encoding run here; the decisions are the module's.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/form.rs"] pub mod form;
    #[path = "@HAND@/partview.rs"] pub mod partview;
}
use hand::partview as hd;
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
fn hex_list(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn list(xs: &[String]) -> String {
    let s: Vec<String> = xs.iter().map(|x| format!("k{}", dig(x.as_bytes()))).collect();
    if s.is_empty() { "-".into() } else { s.join(",") }
}
fn flag(w: &str) -> bool { w == "1" }
// One case on one lane. Forms (judge.mjs prints the same; a text is hex or `-`, a list `-` or `k<hex>` items by `,`):
// R <roots> <path>      participantRelative: N or S<dig>
// K <roots> <paths>     participantTurn file lists: <resultFiles list>|<changes list>
// C <n> <limit>         participantState cut: <kept ids>|<older ids>
// E <chosen> <project>  participantState with / without a session: V / E
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        match w[0] {
            "R" => match $m::rel_path(&unhex(w[2]), &hex_list(w[1])) {
                None => "N".to_string(),
                Some(r) => format!("S{}", dig(r.as_bytes())),
            },
            "K" => {
                let roots = hex_list(w[1]);
                let paths = hex_list(w[2]);
                let flags = $m::keep_flags(&paths, &roots);
                assert_eq!(flags.len(), paths.len());
                let kept: Vec<String> = paths.iter().zip(flags.iter())
                    .filter(|(_, f)| **f).map(|(p, _)| $m::rel_path(p, &roots).unwrap()).collect();
                format!("{}|{}", list(&kept), list(&kept))
            }
            "C" => {
                let n: usize = w[1].parse().unwrap();
                let cut = $m::turn_cut(n, w[2].parse().unwrap()).min(n);
                let ids: Vec<String> = (0..n).map(|i| format!("t{i}")).collect();
                format!("{}|{}", ids[cut..].join(","), ids[..cut].join(","))
            }
            "E" => if $m::has_view(flag(w[1]), flag(w[2])) { "V".to_string() } else { "E".to_string() },
            _ => panic!("bad case {}", $line),
        }
    }};
}

// Perf cells (brief): keep_flags L 10,000 paths / 3 roots, M 500 paths; rel_path M a long path; turn_cut tiny
// (loop inside the timer, smoke only). Deterministic inputs.
fn rng(seed: u64) -> impl FnMut() -> u64 { let mut s = seed; move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s } }
fn word(r: u64, len: u64) -> String { (0..len).map(|i| (b'a' + ((r >> (i % 20 * 3)) % 26) as u8) as char).collect() }
fn perf_path(next: &mut impl FnMut() -> u64, root: &str, max: usize) -> String {
    let mut p = String::from(root);
    while p.len() < max - 20 {
        let r = next();
        if r % 6 == 0 { break; }
        p.push('/');
        p.push_str(&word(r, 3 + r % 12));
    }
    p
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

struct Cell { name: &'static str, n: usize, roots: Vec<String>, paths: Vec<String> }

fn cell(id: &str) -> &'static Cell {
    let mut next = rng(0x9E3779B97F4A7C15);
    let roots: Vec<String> = ["/Users/me/proj", "/Volumes/real/proj", "/Users/me/other"].iter().map(|s| s.to_string()).collect();
    let (name, n) = match id {
        "keep_l" => ("keep_flags L", 10_000),
        "keep_m" => ("keep_flags M", 500),
        "rel_m" => ("rel_path M", 1_000),
        "cut" => ("turn_cut", 1_000_000),
        _ => panic!("bad cell {id}"),
    };
    let paths: Vec<String> = match id {
        "keep_l" | "keep_m" => (0..n).map(|_| {
            let r = next();
            let root = match r % 4 { 0 => roots[0].as_str(), 1 => roots[1].as_str(), 2 => roots[2].as_str(), _ => "/etc" };
            perf_path(&mut next, root, 120)
        }).collect(),
        "rel_m" => (0..n).map(|_| perf_path(&mut next, &roots[1], 4000)).collect(),
        _ => Vec::new(),
    };
    Box::leak(Box::new(Cell { name, n, roots, paths }))
}

macro_rules! runner {
    ($m:ident, $c:ident, $id:expr) => {{
        let f: Box<dyn Fn() -> u64> = match $id {
            "keep_l" | "keep_m" => Box::new(move || $m::keep_flags(black_box(&$c.paths), black_box(&$c.roots))
                .iter().filter(|f| **f).count() as u64),
            "rel_m" => Box::new(move || $c.paths.iter()
                .map(|p| $m::rel_path(black_box(p), black_box(&$c.roots)).map_or(0, |r| r.len()) as u64).sum()),
            _ => Box::new(move || (0..$c.n).map(|i| $m::turn_cut(black_box(i % 400), black_box((i % 97) as i64)) as u64).sum()),
        };
        f
    }};
}

fn lanes(id: &str) -> (&'static Cell, Box<dyn Fn() -> u64>, Box<dyn Fn() -> u64>) {
    let c = cell(id);
    (c, runner!(hd, c, id), runner!(sol, c, id))
}

fn perf(rounds: usize, id: &str) {
    let (c, h, p) = lanes(id);
    let fs = [("hand", h), ("pruv", p)];
    let mut times = [Vec::new(), Vec::new()];
    let mut check = [0u64; 2];
    for f in &fs { black_box((f.1)()); }
    for r in 0..rounds {
        for k in 0..2 {
            let i = (r + k) % 2;
            let t = Instant::now();
            check[i] = black_box((fs[i].1)());
            times[i].push(t.elapsed().as_nanos());
        }
    }
    for i in 0..2 {
        let m = median(times[i].clone());
        println!("{{\"cell\":\"{}\",\"lane\":\"{}\",\"n\":{},\"median_ns\":{m},\"check\":{}}}", c.name, fs[i].0, c.n, check[i]);
    }
}

fn mem(id: &str, lane: &str) {
    let (_, h, p) = lanes(id);
    let f = if lane == "hand" { h } else { p };
    let (a0, base) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
    PEAK.store(base, Ordering::Relaxed);
    black_box(f());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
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
        "mem" => mem(&args[2], &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell> | mem <cell> <hand|pruv>"),
    }
}
