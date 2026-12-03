#![allow(dead_code, unused_imports)]
// LMAP-C harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Text goes in and out as hex ("x" + hex) so any byte fits.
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

// An owned Pruv string result: String on rs/rust, PruvOwned<u8> on rs/llvm (run.py adds that impl).
trait Out { fn bytes(self) -> Vec<u8>; }
impl Out for String { fn bytes(self) -> Vec<u8> { self.into_bytes() } }
@OUTIMPL@

fn hex(b: &[u8]) -> String { let mut s = String::from("x"); for c in b { s.push_str(&format!("{c:02x}")); } s }
fn unhex(s: &str) -> String {
    let s = &s[1..];
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn opt_hand(o: Option<String>) -> String { o.map_or("N".into(), |v| format!("S{}", hex(v.as_bytes()))) }
// The Pruv drivers return "N" or "S" + value.
fn opt_pruv(t: Vec<u8>) -> String { if t[0] == b'N' { "N".into() } else { format!("S{}", hex(&t[1..])) } }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "L" => {
            let (win, name) = (w[1] == "1", unhex(w[2]));
            format!("{}|{}", hand::listable(&name, win), sol::listable(&name, win))
        }
        "M" => {
            let (f, t, p) = (unhex(w[1]), unhex(w[2]), unhex(w[3]));
            format!("{}|{}", hex(hand::map_path(&f, &t, &p).as_bytes()), hex(&sol::map_path(&f, &t, &p).bytes()))
        }
        "S" => { let s = unhex(w[1]); format!("{}|{}", opt_hand(hand::linux_start_id(&s)), opt_pruv(sol::linux_start_id_test(&s).bytes())) }
        "P" => { let s = unhex(w[1]); format!("{}|{}", opt_hand(hand::ps_start_id(&s)), opt_pruv(sol::ps_start_id_test(&s).bytes())) }
        "B" => { let s = unhex(w[1]); format!("{}|{}", hex(hand::linux_boot_id(&s).as_bytes()), hex(&sol::linux_boot_id(&s).bytes())) }
        "D" => { let s = unhex(w[1]); format!("{}|{}", hex(hand::darwin_boot_id(&s).as_bytes()), hex(&sol::darwin_boot_id(&s).bytes())) }
        _ => panic!("bad case {line}"),
    }
}

// Deterministic workspace-like paths for perf: depth 1..8 segments, some dot or skipped segments, either separator.
fn perf_paths(n: usize) -> Vec<String> {
    const SEG: [&str; 12] = ["src", "backend", "node_modules", ".git", "a", "project-relocate", "venv", "..", ".",
        "사진", "index.ts", "x"];
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        let depth = 1 + (s % 8) as usize;
        let mut p = String::from("/home/me/work");
        for k in 0..depth { p.push('/'); p.push_str(SEG[((s >> (5 * k + 3)) % 12) as usize]); }
        p
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let paths = perf_paths(n);
    let stat = "1234 (my (odd) proc) S 1 1234 1234 0 -1 4194560 100 0 0 0 1 2 0 0 20 0 1 0 987654321 1000 50 18446744073709551615";
    let lanes: [(&str, &dyn Fn() -> u64); 6] = [
        ("listable_hand", &|| paths.iter().map(|p| hand::listable(black_box(p), false) as u64).sum()),
        ("listable_pruv", &|| paths.iter().map(|p| sol::listable(black_box(p), false) as u64).sum()),
        ("map_hand", &|| paths.iter().map(|p| hand::map_path(black_box("/home/me/work"), "/srv/new", black_box(p)).len() as u64).sum()),
        ("map_pruv", &|| paths.iter().map(|p| sol::map_path(black_box("/home/me/work"), "/srv/new", black_box(p)).bytes().len() as u64).sum()),
        ("procid_hand", &|| (0..n).map(|i| {
            hand::linux_start_id(black_box(stat)).map_or(0, |s| s.len() as u64) + hand::darwin_boot_id(black_box("{ sec = 1764800000, usec = 1 }")).len() as u64 + i as u64 * 0 }).sum()),
        ("procid_pruv", &|| (0..n).map(|i| {
            sol::linux_start_id_test(black_box(stat)).bytes().len() as u64 - 1 + sol::darwin_boot_id(black_box("{ sec = 1764800000, usec = 1 }")).bytes().len() as u64 + i as u64 * 0 }).sum()),
    ];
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
