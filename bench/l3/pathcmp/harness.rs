#![allow(dead_code, unused_imports)]
// LMAP-Y harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// Compiled Pruv modules: @SOLC@ (cmp.pruv), @SOLP@ (pieces.pruv); hand Rust: hand/{form,cmp,pieces}.rs.
// A piece the back end cannot build (gap) is replaced by a stub, and its lines print `wait|wait`.
#[path = "@SOLC@"] mod solc;
#[path = "@SOLP@"] mod solp;
mod hand {
    #[path = "@HAND@/form.rs"] pub mod form;
    #[path = "@HAND@/cmp.rs"] pub mod cmp;
    #[path = "@HAND@/pieces.rs"] pub mod pieces;
}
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

const HAVE_C: bool = @HAVE_C@;
const HAVE_P: bool = @HAVE_P@;

fn hex(b: &[u8]) -> String { if b.is_empty() { "~".into() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }
fn unhex(s: &str) -> String {
    if s == "~" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

// Canonical lines (judge.mjs prints the same):
//   W: N | S<hex>   C: same | case | different   S, K: true | false   P: [hex,hex,...]
fn form_line(r: Option<String>) -> String { match r { None => "N".into(), Some(s) => format!("S{}", hex(s.as_bytes())) } }
fn cmp_line(r: i64) -> String { ["same", "case", "different"].get(r as usize).map(|s| s.to_string()).unwrap_or(format!("bad{r}")) }
fn list_line(v: Vec<String>) -> String { format!("[{}]", v.iter().map(|s| hex(s.as_bytes())).collect::<Vec<_>>().join(",")) }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let p = |i: usize| w[i].parse::<i64>().unwrap();
    match w[0] {
        "W" => {
            if !HAVE_C { return "wait|wait".into(); }
            let a = unhex(w[1]);
            format!("{}|{}", form_line(hand::cmp::windows_form(&a)), form_line(solc::windows_form(&a)))
        }
        "C" => {
            if !HAVE_C { return "wait|wait".into(); }
            let (a, b) = (unhex(w[2]), unhex(w[3]));
            format!("{}|{}", cmp_line(hand::cmp::compare_paths(&a, &b, p(1))), cmp_line(solc::compare_paths(&a, &b, p(1))))
        }
        "S" => {
            if !HAVE_C { return "wait|wait".into(); }
            let (a, b) = (unhex(w[2]), unhex(w[3]));
            format!("{}|{}", hand::cmp::same_path(&a, &b, p(1)), solc::same_path(&a, &b, p(1)))
        }
        "K" => {
            if !HAVE_C { return "wait|wait".into(); }
            let (r, q) = (unhex(w[3]), unhex(w[4]));
            let allow = w[2] == "1";
            format!("{}|{}", hand::cmp::within_key(&r, &q, allow, p(1)), solc::within_key(&r, &q, allow, p(1)))
        }
        "P" => {
            if !HAVE_P { return "wait|wait".into(); }
            let (a, b) = (unhex(w[3]), unhex(w[4]));
            let has = w[2] == "1";
            format!("{}|{}", list_line(hand::pieces::path_pieces(&a, has, &b, p(1))), list_line(solp::path_pieces(&a, has, &b, p(1))))
        }
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf input: n win32 path pairs (drive, long, UNC, forward slashes, case changes) of 3..9 parts.
fn perf_paths(n: usize, seed: u64) -> Vec<(String, String)> {
    let mut s = seed;
    let mut next = move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    (0..n).map(|_| {
        let r = next();
        let head = ["C:\\", "c:/", "\\\\?\\C:\\", "\\\\server\\share\\", "\\\\?\\UNC\\srv\\sh\\", "D:\\"][(r % 6) as usize];
        let mut a = head.to_string();
        let parts = 3 + (r >> 8) % 7;
        for k in 0..parts {
            let x = next();
            for i in 0..(3 + x % 10) { a.push((b'a' + ((x >> (i * 3)) % 26) as u8) as char); }
            if k + 1 < parts { a.push(if x % 3 == 0 { '/' } else { '\\' }); }
        }
        let b = match next() % 3 { 0 => a.clone(), 1 => a.to_ascii_uppercase(), _ => a.replace('\\', "/") };
        (a, b)
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let pairs = perf_paths(n, 0x9E3779B97F4A7C15);
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = Vec::new();
    if HAVE_C {
        lanes.push(("compare_hand", Box::new(|| pairs.iter().map(|(a, b)| hand::cmp::compare_paths(black_box(a), black_box(b), 0) as u64).sum())));
        lanes.push(("compare_pruv", Box::new(|| pairs.iter().map(|(a, b)| solc::compare_paths(black_box(a), black_box(b), 0) as u64).sum())));
    }
    if HAVE_P {
        lanes.push(("pieces_hand", Box::new(|| pairs.iter().map(|(a, b)| hand::pieces::path_pieces(black_box(a), true, black_box(&b[..b.len() / 2]), 0).len() as u64).sum())));
        lanes.push(("pieces_pruv", Box::new(|| pairs.iter().map(|(a, b)| solp::path_pieces(black_box(a), true, black_box(&b[..b.len() / 2]), 0).len() as u64).sum())));
    }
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
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / n as f64);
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
