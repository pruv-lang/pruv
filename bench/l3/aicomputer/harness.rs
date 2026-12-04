#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-EY harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. The index list is Vec<i64> on rs/rust and PruvOwned<i64>
// on rs/llvm; both are read through `as_slice()`. Case lines are the judge's host prep (judge.mjs); strings are
// `x<UTF-8 hex>`. The same driver (a macro) runs over both modules.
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
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn hx(b: &[u8]) -> String { let mut o = String::new(); for c in b { o.push_str(&format!("{c:02x}")); } o }
// The clip result is a String on rs/rust and PruvOwned<u8> on rs/llvm; both are read as bytes.
trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

struct Toks<'a>(std::vec::IntoIter<&'a str>);
impl<'a> Toks<'a> {
    fn w(&mut self) -> &'a str { self.0.next().unwrap() }
    fn s(&mut self) -> String { let w = self.w(); assert!(w.starts_with('x'), "{w}"); unhex(&w[1..]) }
    fn i(&mut self) -> i64 { self.w().parse().unwrap() }
    fn b(&mut self) -> bool { self.i() == 1 }
}

macro_rules! driver {
    ($m:ident, $name:ident) => {
        mod $name {
            use super::*;
            pub fn case(line: &str) -> String {
                let mut t = Toks(line.split(' ').collect::<Vec<_>>().into_iter());
                match t.w() {
                    "C" => { let s = t.s(); format!("S{}", hx($m::clip_name(&s).bytes())) }
                    "R" => {
                        let (kind, q, n) = (t.i(), t.s(), t.i());
                        let (mut ids, mut names) = (Vec::new(), Vec::new());
                        for _ in 0..n { ids.push(t.s()); names.push(t.s()); }
                        $m::resolve_pick(kind, &q, &ids, &names).to_string()
                    }
                    "P" => {
                        let (kind, off, n) = (t.i(), t.i(), t.i());
                        let from = $m::page_window(kind, off, n);
                        let rows: Vec<String> = (0..n).map(|_| {
                            let id = t.s();
                            let sup = t.b();
                            let here = $m::is_here(&id);
                            format!("{}{}", here as i64, $m::page_extra(here, sup) as i64)
                        }).collect();
                        format!("{from};{}", rows.join(","))
                    }
                    "K" => {
                        let phase = t.w();
                        let (participant, mutate, thr, is_obj, n) = (t.b(), t.b(), t.w(), t.b(), t.i());
                        let keys: Vec<String> = (0..n).map(|_| t.s()).collect();
                        let p = if phase == "-" { 0 } else { $m::phase_code(&unhex(&phase[1..])) };
                        let r = $m::failure_code(p, 0, mutate);
                        if r != 0 { return format!("{r};-"); }
                        let sent = if is_obj {
                            $m::sender_keep(&keys, participant).as_slice().iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
                        } else { "*".to_string() };
                        let code = if thr == "n" { 0 } else if thr == "o" { 8 } else { $m::error_code(&unhex(&thr[1..])) };
                        format!("{};{sent}", $m::failure_code(1, code, mutate))
                    }
                    k => panic!("case kind {k}"),
                }
            }
        }
    };
}
driver!(hand, dh);
driver!(sol, ds);

// Deterministic perf input: 200 computers (this one first), names of 8..40 chars; clip texts around the 500-unit cap
// (ASCII, Hangul, emoji); queries that hit one row, two rows, no row, 'local' and a blank.
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut ids: Vec<String> = vec!["local".to_string()];
    let mut names: Vec<String> = vec!["이 맥".to_string()];
    for k in 1..200 {
        ids.push(format!("host-{:08x}", (k as u64).wrapping_mul(0x9E3779B97F4A7C15) >> 32));
        names.push(if k % 50 == 7 { "Shared Desk".to_string() } else { format!("Office PC {k} {}", "x".repeat(pick(&mut s, 30))) });
    }
    let queries: Vec<String> = (0..64).map(|k| match k % 8 {
        0 => format!("  {}  ", ids[1 + pick(&mut s, 199)].to_uppercase()),
        1 => names[1 + pick(&mut s, 199)].to_lowercase(),
        2 => "shared desk".to_string(),
        3 => "nobody".to_string(),
        4 => " LOCAL ".to_string(),
        5 => "\t".to_string(),
        _ => ids[1 + pick(&mut s, 199)].clone(),
    }).collect();
    let texts: Vec<String> = (0..64).map(|k| match k % 4 {
        0 => "a".repeat(400 + pick(&mut s, 200)),
        1 => "가".repeat(400 + pick(&mut s, 200)),
        2 => format!("{}{}", "b".repeat(498), "😀".repeat(1 + pick(&mut s, 3))),
        _ => format!("Office PC 1 (host-1), {}", "Desk (h), ".repeat(pick(&mut s, 80))),
    }).collect();
    let codes: Vec<(i64, i64, bool)> = (0..64).map(|_| (pick(&mut s, 5) as i64, pick(&mut s, 9) as i64, pick(&mut s, 2) == 1)).collect();
    let (is, ns, qs, ts, cs) = (&ids, &names, &queries, &texts, &codes);
    let lanes: [(&str, &dyn Fn() -> u64); 6] = [
        ("clip_hand", &|| (0..n).map(|k| hand::clip_name(black_box(&ts[k % 64])).bytes().len() as u64).sum()),
        ("clip_pruv", &|| (0..n).map(|k| sol::clip_name(black_box(&ts[k % 64])).bytes().len() as u64).sum()),
        ("resolve_hand", &|| (0..n).map(|k| (hand::resolve_pick(1, black_box(&qs[k % 64]), black_box(is), black_box(ns)) + 4) as u64).sum()),
        ("resolve_pruv", &|| (0..n).map(|k| (sol::resolve_pick(1, black_box(&qs[k % 64]), black_box(is), black_box(ns)) + 4) as u64).sum()),
        ("failure_hand", &|| (0..n).map(|k| { let (p, c, m) = cs[k % 64]; hand::failure_code(black_box(p), black_box(c), black_box(m)) as u64 }).sum()),
        ("failure_pruv", &|| (0..n).map(|k| { let (p, c, m) = cs[k % 64]; sol::failure_code(black_box(p), black_box(c), black_box(m)) as u64 }).sum()),
    ];
    let cell = |name: &str| -> bool { (name.starts_with("resolve") && n <= 1000) || (!name.starts_with("resolve") && n > 1000) };
    for (name, f) in lanes.iter() {
        if !cell(name) { continue; }
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t0 = Instant::now();
            sum = black_box(f());
            times.push(t0.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}|{}", dh::case(line), ds::case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
