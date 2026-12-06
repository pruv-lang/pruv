#![allow(dead_code, unused_imports)]
// LMAP-NT harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust hand/{form,partview}.rs. A Pruv `String` result is a std String on
// rs/rust and a PruvOwned<u8> on rs/llvm, read through the `Bytes` trait (run.py fills @OUTIMPL@ with the llvm impl).
// The host steps (joining the roots and paths into text + i64 ends, filling kept entries from rel_path, slicing the
// turns by the cut) run here; the decisions are the module's.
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
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn text<T: Bytes>(t: T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }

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
// The joined text and the cumulative byte ends of a list (the host side of every entry).
fn joined(xs: &[String]) -> (String, Vec<i64>) {
    let mut s = String::new();
    let mut ends = Vec::new();
    for x in xs { s.push_str(x); ends.push(s.len() as i64); }
    (s, ends)
}

// One case on one lane. Forms (judge.mjs prints the same; a text is hex or `-`, a list `-` or `k<hex>` items by `,`):
// R <roots> <path>      participantRelative: N or S<dig>
// K <roots> <paths>     participantTurn file lists: <resultFiles list>|<changes list>
// C <n> <limit>         participantState cut: <kept ids>|<older ids>
// E <chosen> <project>  participantState with / without a session: V / E
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        match w[0] {
            "R" => {
                let (roots, ends) = joined(&hex_list(w[1]));
                let r = text($m::rel_path(&unhex(w[2]), &roots, &ends));
                if r.is_empty() { "N".to_string() } else { format!("S{}", dig(r.as_bytes())) }
            }
            "K" => {
                let (roots, root_ends) = joined(&hex_list(w[1]));
                let paths = hex_list(w[2]);
                let (text_all, ends) = joined(&paths);
                let flags = $m::keep_flags(&text_all, &ends, &roots, &root_ends);
                let kept: Vec<String> = paths.iter().zip(flags.as_slice().iter())
                    .filter(|(_, f)| **f == 1).map(|(p, _)| text($m::rel_path(p, &roots, &root_ends))).collect();
                format!("{}|{}", list(&kept), list(&kept))
            }
            "C" => {
                let n: i64 = w[1].parse().unwrap();
                let cut = ($m::turn_cut(n, w[2].parse().unwrap()).min(n)) as usize;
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

fn perf(rounds: usize, cell: &str) {
    let mut next = rng(0x9E3779B97F4A7C15);
    let roots = ["/Users/me/proj", "/Volumes/real/proj", "/Users/me/other"];
    let (rt, rends) = joined(&roots.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    match cell {
        "keep_l" | "keep_m" => {
            let n = if cell == "keep_l" { 10_000 } else { 500 };
            let paths: Vec<String> = (0..n).map(|_| {
                let r = next();
                let root = match r % 4 { 0 => roots[0], 1 => roots[1], 2 => roots[2], _ => "/etc" };
                perf_path(&mut next, root, 120)
            }).collect();
            let (pt, pends) = joined(&paths);
            lanes!(format!("keep_flags {}", cell), n, rounds, |m| m::keep_flags(black_box(&pt), black_box(&pends), black_box(&rt), black_box(&rends))
                .as_slice().iter().sum::<i64>() as u64);
        }
        "rel_m" => {
            let n = 1_000;
            let paths: Vec<String> = (0..n).map(|_| perf_path(&mut next, roots[1], 4000)).collect();
            lanes!("rel_path M", n, rounds, |m| paths.iter()
                .map(|p| text(m::rel_path(black_box(p), black_box(&rt), black_box(&rends))).len() as u64).sum());
        }
        "cut" => {
            let n = 1_000_000;
            lanes!("turn_cut", n, rounds, |m| (0..n as i64).map(|i| m::turn_cut(black_box(i % 400), black_box(i % 97)) as u64).sum());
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
