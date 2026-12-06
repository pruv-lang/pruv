#![allow(dead_code, unused_imports)]
// LMAP-NV harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust hand/filecheck.rs. A Pruv `String` result is a std String on rs/rust
// and a PruvOwned<u8> on rs/llvm, read through the `Bytes` trait (run.py fills @OUTIMPL@ with the llvm impl). The host
// steps (the errno string table, the callee answers as flags, the temp-folder test) run here; the decisions are the
// module's.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/filecheck.rs"] pub mod filecheck;
}
use hand::filecheck as hd;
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

// The host's errno table: raw lstat error index (judge.mjs ERR) -> 0 other, 1 denied (EACCES / EPERM), 2 missing
// (ENOENT / ENOTDIR); raw access error index (RERR) -> read denied (EACCES / EPERM).
const ERR: [&str; 7] = ["-", "EACCES", "EPERM", "ENOENT", "ENOTDIR", "EIO", "ELOOP"];
const RERR: [&str; 4] = ["-", "EACCES", "EPERM", "EIO"];
fn errno_code(raw: &str) -> i64 {
    match raw { "EACCES" | "EPERM" => 1, "ENOENT" | "ENOTDIR" => 2, _ => 0 }
}
fn read_denied(raw: &str) -> bool { raw == "EACCES" || raw == "EPERM" }

// The host's withinPath stand-in (the judge prelude's): the folder is the root or under it with its separator.
fn within(root: &str, folder: &str, slash: bool) -> bool {
    let sep = if slash { '/' } else { '\\' };
    folder == root || folder.starts_with(&(if root.ends_with(sep) { root.to_string() } else { format!("{root}{sep}") }))
}
const TEMPS: [&str; 2] = ["/private/tmp", "/tmp"];

// One case on one lane. Forms (judge.mjs prints the same):
// V <flags> <err> <rerr>  file_verdict: the packed verdict
// L <root> <folder> <sep> place_flags + place_folder: t<temporary>i<inside>f<folder digest>
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        match w[0] {
            "V" => {
                let mut flags: i64 = w[1].parse().unwrap();
                flags |= errno_code(ERR[w[2].parse::<usize>().unwrap()]) << 9;
                if read_denied(RERR[w[3].parse::<usize>().unwrap()]) { flags |= 2048; }
                $m::file_verdict(flags).to_string()
            }
            "L" => {
                let root = unhex(w[1]);
                let folder = unhex(w[2]);
                let slash = w[3] == "1";
                let bits = (!root.is_empty()) as i64 | ((!root.is_empty() && within(&root, &folder, slash)) as i64) << 1
                    | (TEMPS.iter().any(|t| within(t, &folder, slash)) as i64) << 2;
                let fl = $m::place_flags(bits);
                let f = text($m::place_folder(fl & 1, &root, &folder, slash as i64));
                format!("t{}i{}f{}", fl >> 1 & 1, fl & 1, dig(f.as_bytes()))
            }
            _ => panic!("bad case {}", $line),
        }
    }};
}

// Perf cells (brief): file_verdict batch L 100,000 packed rows, place_folder M a long relative path, one tiny verdict
// (loop inside the timer, smoke only). Deterministic inputs.
fn rng(seed: u64) -> impl FnMut() -> u64 { let mut s = seed; move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s } }
fn word(r: u64, len: u64) -> String { (0..len).map(|i| (b'a' + ((r >> (i % 20 * 3)) % 26) as u8) as char).collect() }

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
    match cell {
        "verdict_l" => {
            let n = 100_000;
            let rows: Vec<i64> = (0..n).map(|_| (next() % 65536) as i64).collect();
            lanes!("file_verdict L", n, rounds, |m| rows.iter().map(|&f| m::file_verdict(black_box(f)) as u64).sum());
        }
        "place_m" => {
            let n = 1_000;
            let root = "/Users/me/proj";
            let folders: Vec<String> = (0..n).map(|_| {
                let mut p = String::from(root);
                for _ in 0..40 { let r = next(); p.push('/'); p.push_str(&word(r, 3 + r % 12)); }
                p
            }).collect();
            lanes!("place_folder M", n, rounds, |m| folders.iter()
                .map(|f| text(m::place_folder(black_box(1), black_box(root), black_box(f), black_box(1))).len() as u64).sum());
        }
        "tiny" => {
            let n = 1_000_000;
            lanes!("file_verdict tiny", n, rounds, |m| (0..n as i64).map(|i| m::file_verdict(black_box(i & 0x7fff)) as u64).sum());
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
