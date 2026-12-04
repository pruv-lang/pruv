#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-EP harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> name|within|next <n>` times
// both lanes. The compiled Pruv module is @SOL@; the hand Rust is @HAND@/{form,wsfolder}.rs. A case line is the first
// column judge.mjs prints (README.md "Entries"): a letter, then tokens; bools are 0/1, texts are `x` + UTF-8 hex, a
// list is `_` (empty) or comma-joined. The output is what judge.mjs prints for the same line (README.md "Verdicts").
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/form.rs"] pub mod form;
    #[path = "@HAND@/wsfolder.rs"] pub mod wsfolder;
}
use hand::wsfolder as hw;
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
// both lanes' owned texts as bytes (hand: String, Pruv: PruvOwned<u8>)
trait Bytes { fn bytes_of(&self) -> &[u8]; }
impl Bytes for String { fn bytes_of(&self) -> &[u8] { self.as_bytes() } }
@OWNED@
fn hx<T: Bytes + ?Sized>(s: &T) -> String { let mut o = String::from("x"); for b in s.bytes_of() { o.push_str(&format!("{b:02x}")); } o }
fn txt<T: Bytes>(s: &T) -> &str { std::str::from_utf8(s.bytes_of()).unwrap() }
fn ints(w: &str) -> Vec<i64> { if w == "_" { Vec::new() } else { w.split(',').map(|x| x.parse().unwrap()).collect() } }
fn b(x: bool) -> i64 { x as i64 }

macro_rules! verdict {
    ($m:ident, $w:expr) => {{
        let w: &Vec<&str> = $w;
        let t = |i: usize| unhex(w[i]);
        let n = |i: usize| w[i].parse::<i64>().unwrap();
        let f = |i: usize| w[i] == "1";
        let sess = |code: i64, mine: bool, nows: bool| format!("{}|{}|{}|{}", code, $m::lock_key(code, mine, nows),
            b($m::session_problem(code)), b($m::outside_problem(code)));
        match w[0] {
            "K" => b($m::within(&t(2), &t(3), n(1))).to_string(),
            "V" => $m::workspace_code(&t(2), n(1), n(3), f(4), f(5), &t(6), &t(7)).to_string(),
            "F" => {
                let code = $m::folder_within_code(&t(4), &t(5), &t(6), n(1), n(7), f(8), n(9), f(10), &t(11));
                sess(code, f(2), f(3))
            }
            "S" => {
                let code = $m::session_path_code(&t(2), &t(3), n(4), f(5), f(6), &t(7), &t(8), n(9), f(10), &t(11),
                    &t(12), n(1), n(13), f(14), n(15), f(16), &t(17));
                sess(code, true, false)
            }
            "O" => $m::outside_code(&t(2), n(1), n(3), f(4), f(5)).to_string(),
            "R" => $m::folder_root_code(&t(2), n(1), n(3), f(4), &t(5), f(6), n(7), f(8), &t(9), n(10), f(11), &t(12),
                f(13), f(14), f(15), f(16), f(17)).to_string(),
            "N" => hx(&$m::real_folder_name(&t(1))),
            "M" => {
                let k = $m::next_folder_name(&ints(w[2]));
                if k == 0 { "0|-".to_string() } else {
                    format!("{}|{}", k, hx(&$m::candidate_name(txt(&$m::real_folder_name(&t(1))), k)))
                }
            }
            _ => panic!("bad case {}", w[0]),
        }
    }};
}

const WIDTH: [(&str, usize); 8] = [("K", 4), ("V", 8), ("F", 12), ("S", 18), ("O", 6), ("R", 18), ("N", 2), ("M", 3)];

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let width = WIDTH.iter().find(|(k, _)| *k == w[0]).unwrap_or_else(|| panic!("bad case {line}")).1;
    assert_eq!(w.len(), width, "bad case {line}");
    format!("{}\t{}", verdict!(hw, &w), verdict!(sol, &w))
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// n display names of 1..=255 bytes: mostly ASCII words with spaces and dots, some Hangul and accents, some of the
// dropped characters, every 50th a reserved name (CON.txt, lpt3), every 97th ending in dots and spaces.
fn names(n: usize) -> Vec<String> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let pool: [&str; 12] = ["report", " ", ".", "-", "한글", "é", "2026", ":", "?", "Project", "_v", "\u{1}"];
    (0..n).map(|i| {
        let cap = 1 + (xs(&mut s) % 255) as usize;
        let mut out = String::new();
        if i % 50 == 0 { out.push_str(if i % 100 == 0 { "CON.txt" } else { "lpt3" }); }
        while out.len() < cap {
            let p = pool[(xs(&mut s) % pool.len() as u64) as usize];
            if out.len() + p.len() > cap { break; }
            out.push_str(p);
        }
        if i % 97 == 0 { while out.len() + 2 <= 255 && out.len() < cap + 2 { out.push_str(". "); } }
        out
    }).collect()
}

struct Pair { root_key: String, path: String, canonical: String, canon_key: String }

// n darwin path pairs of up to 200 bytes: the path under /Users/me/Projects, its canonical equal (7 in 8), differing in
// case (1 in 16) or moved (1 in 16); the root key is the projects folder, or a sibling (outside) for every 9th.
fn pairs(n: usize) -> Vec<Pair> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|i| {
        let cap = 24 + (xs(&mut s) % 177) as usize;
        let mut path = String::from("/Users/me/Projects");
        while path.len() < cap {
            let seg = format!("/{:x}", xs(&mut s) & 0xffff_ffff);
            if path.len() + seg.len() > cap { break; }
            path.push_str(&seg);
        }
        let canonical = match i % 16 { 3 => path.to_uppercase(), 11 => format!("/Volumes/x{}", &path[6..]), _ => path.clone() };
        let root_key = if i % 9 == 4 { "/Users/me/Other".to_string() } else { "/Users/me/Projects".to_string() };
        Pair { root_key, canon_key: canonical.clone(), path, canonical }
    }).collect()
}

// n flag lists for createRealFolder's loop: k taken names (EEXIST) for k up to 1000, then made (or failed, 1 in 10).
fn flags(n: usize) -> Vec<Vec<i64>> {
    let mut s: u64 = 0x0123456789ABCDEF;
    (0..n).map(|i| {
        let k = if i % 20 == 0 { 1000 } else { (xs(&mut s) % 1001) as usize };
        let mut v = vec![1i64; k];
        if k < 1000 { v.push(if i % 10 == 7 { 2 } else { 0 }); }
        v
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn run_pair(rounds: usize, n: usize, lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)>) {
    // hand and Pruv alternate round by round, the first one flipping each round (folderorder's note: the second lane
    // of a back-to-back pair ran 2-3x slower whichever code it was).
    let mut times = [Vec::new(), Vec::new()];
    let mut allocs = [0u64, 0u64];
    let mut check = [0u64, 0u64];
    for (k, (_, f)) in lanes.iter().enumerate() { check[k] = black_box(f()); }
    for r in 0..rounds {
        for s in 0..2 {
            let k = (r + s) % 2;
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            check[k] = black_box((lanes[k].1)());
            times[k].push(t.elapsed().as_nanos());
            allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
        }
    }
    for k in 0..2 {
        let m = median(std::mem::take(&mut times[k]));
        println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{},\"check\":{}}}",
            lanes[k].0, m as f64 / n as f64, allocs[k] / rounds as u64, check[k]);
    }
}

fn fold(a: u64, x: u64) -> u64 { a.wrapping_mul(31).wrapping_add(x + 1) }

macro_rules! name_lane {
    ($m:ident, $v:expr) => {{
        let v: &Vec<String> = $v;
        Box::new(move || black_box(v).iter().fold(0u64, |a, x| {
            let r = $m::real_folder_name(x);
            fold(a, r.bytes_of().len() as u64 ^ r.bytes_of()[0] as u64)
        })) as Box<dyn Fn() -> u64 + '_>
    }};
}
macro_rules! within_lane {
    ($m:ident, $v:expr) => {{
        let v: &Vec<Pair> = $v;
        Box::new(move || black_box(v).iter().fold(0u64, |a, p| fold(a,
            $m::folder_within_code(&p.root_key, &p.path, &p.canonical, 1, 0, true, 0, false, &p.canon_key) as u64)))
            as Box<dyn Fn() -> u64 + '_>
    }};
}
macro_rules! next_lane {
    ($m:ident, $v:expr) => {{
        let v: &Vec<Vec<i64>> = $v;
        Box::new(move || black_box(v).iter().fold(0u64, |a, f| fold(a, $m::next_folder_name(f) as u64)))
            as Box<dyn Fn() -> u64 + '_>
    }};
}

fn perf(rounds: usize, cell: &str, n: usize) {
    match cell {
        "name" => { let v = names(n); run_pair(rounds, n, vec![("name_hand", name_lane!(hw, &v)), ("name_pruv", name_lane!(sol, &v))]); }
        "within" => { let v = pairs(n); run_pair(rounds, n, vec![("within_hand", within_lane!(hw, &v)), ("within_pruv", within_lane!(sol, &v))]); }
        "next" => { let v = flags(n); run_pair(rounds, n, vec![("next_hand", next_lane!(hw, &v)), ("next_pruv", next_lane!(sol, &v))]); }
        _ => panic!("cell name|within|next"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> name|within|next <n>"),
    }
}
