#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-EY harness (LMAP-AAG: Rust shape, enums built here only; peak heap): `cases <file>` prints `<hand>|<pruv>` per
// case line; `perf <rounds> <n>` times both lanes, hand and Pruv alternating. The compiled Pruv module is @SOL@, the
// hand Rust is @HAND@. Case lines are the judge's host prep (judge.mjs); strings are `x<UTF-8 hex>`. The numbers on a
// case line and in an answer are the harness's packet form of the enums. The same driver (a macro) runs over both modules.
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
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn hx(b: &[u8]) -> String { let mut o = String::new(); for c in b { o.push_str(&format!("{c:02x}")); } o }
// The clip result is a String on rs/rust and PruvText on rs/llvm; both are read as bytes.
trait Text { fn utf8(&self) -> &[u8]; }
impl Text for String { fn utf8(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

struct Toks<'a>(std::vec::IntoIter<&'a str>);
impl<'a> Toks<'a> {
    fn w(&mut self) -> &'a str { self.0.next().unwrap() }
    fn s(&mut self) -> String { let w = self.w(); assert!(w.starts_with('x'), "{w}"); unhex(&w[1..]) }
    fn i(&mut self) -> i64 { self.w().parse().unwrap() }
    fn b(&mut self) -> bool { self.i() == 1 }
}

// What a perf round reads, before it is turned into each module's own types.
struct Raw {
    rows: Vec<(String, String)>,
    queries: Vec<String>,
    texts: Vec<String>,
    codes: Vec<(i64, i64, bool)>,
}

macro_rules! driver {
    ($m:ident, $name:ident) => {
        pub mod $name {
            use super::*;
            fn pick_code(p: $m::Pick) -> i64 {
                match p {
                    $m::Pick::Here => -1,
                    $m::Pick::Invalid => -2,
                    $m::Pick::Ambiguous => -3,
                    $m::Pick::NotFound => -4,
                    $m::Pick::Row(i) => i as i64,
                }
            }
            fn failure_code(f: $m::Failure) -> i64 {
                match f {
                    $m::Failure::Go => 0,
                    $m::Failure::ComputerDisconnected => 1,
                    $m::Failure::ComputerVersionMismatch => 2,
                    $m::Failure::RemoteDenied => 3,
                    $m::Failure::Unconfirmed => 4,
                    $m::Failure::Rejected => 5,
                    $m::Failure::Rethrow => 6,
                }
            }
            pub fn case(line: &str) -> String {
                let mut t = Toks(line.split(' ').collect::<Vec<_>>().into_iter());
                match t.w() {
                    "C" => { let s = t.s(); format!("S{}", hx($m::clip_name(&s).utf8())) }
                    "R" => {
                        let (kind, q, n) = (t.i(), t.s(), t.i());
                        let mut rows = Vec::new();
                        for _ in 0..n {
                            let id = t.s();
                            let name = t.s();
                            rows.push($m::Row { id, name });
                        }
                        let computer = match kind {
                            0 => $m::Computer::Absent,
                            1 => $m::Computer::Text(q),
                            _ => $m::Computer::Other,
                        };
                        pick_code($m::resolve_pick(&computer, &rows)).to_string()
                    }
                    "P" => {
                        let (kind, off, n) = (t.i(), t.i(), t.i() as usize);
                        let from = $m::page_start(if kind == 1 { Some(off) } else { None }, n);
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
                        let p = || if phase == "-" { None } else { Some($m::phase_of(&unhex(&phase[1..]))) };
                        let r = failure_code($m::failure(p(), None, mutate));
                        if r != 0 { return format!("{r};-"); }
                        let sent = if is_obj {
                            $m::sender_keep(&keys, participant).as_slice().iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
                        } else { "*".to_string() };
                        let thrown = if thr == "n" { None } else if thr == "o" { Some($m::Thrown::NotText) } else { Some($m::thrown_of(&unhex(&thr[1..]))) };
                        format!("{};{sent}", failure_code($m::failure(p(), thrown, mutate)))
                    }
                    k => panic!("case kind {k}"),
                }
            }

            pub struct Input {
                rows: Vec<$m::Row>,
                queries: Vec<$m::Computer>,
                codes: Vec<(i64, i64, bool)>,
            }
            pub fn input(raw: &Raw) -> Input {
                Input {
                    rows: raw.rows.iter().map(|(id, name)| $m::Row { id: id.clone(), name: name.clone() }).collect(),
                    queries: raw.queries.iter().map(|q| $m::Computer::Text(q.clone())).collect(),
                    codes: raw.codes.clone(),
                }
            }
            fn phase(c: i64) -> Option<$m::Phase> {
                match c {
                    0 => None,
                    1 => Some($m::Phase::Connected),
                    2 => Some($m::Phase::VersionMismatch),
                    3 => Some($m::Phase::Revoked),
                    _ => Some($m::Phase::Other),
                }
            }
            fn thrown(c: i64) -> Option<$m::Thrown> {
                match c {
                    0 => None,
                    1 => Some($m::Thrown::Disconnected),
                    2 => Some($m::Thrown::NotReceived),
                    3 => Some($m::Thrown::VersionMismatch),
                    4 => Some($m::Thrown::Unknown),
                    5 => Some($m::Thrown::Timeout),
                    6 => Some($m::Thrown::Rejected),
                    7 => Some($m::Thrown::OtherText),
                    _ => Some($m::Thrown::NotText),
                }
            }
            #[inline(never)]
            pub fn round(cell: &str, inp: &Input, raw: &Raw, n: usize) -> u64 {
                match cell {
                    "clip" => (0..n).map(|k| $m::clip_name(black_box(&raw.texts[k % 64])).utf8().len() as u64).sum(),
                    "resolve" => (0..n).map(|k| (pick_code($m::resolve_pick(black_box(&inp.queries[k % 64]), black_box(&inp.rows))) + 4) as u64).sum(),
                    _ => (0..n).map(|k| {
                        let (p, c, m) = inp.codes[k % 64];
                        failure_code($m::failure(phase(black_box(p)), thrown(black_box(c)), black_box(m))) as u64
                    }).sum(),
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
    let raw = Raw { rows: ids.into_iter().zip(names).collect(), queries, texts, codes };
    let (hi, si) = (dh::input(&raw), ds::input(&raw));
    // M: resolve (n <= 1000 calls); L: clip and failure.
    let cells: &[&str] = if n <= 1000 { &["resolve"] } else { &["clip", "failure"] };
    for cell in cells {
        let run = |k: usize| if k == 0 { dh::round(cell, &hi, &raw, n) } else { ds::round(cell, &si, &raw, n) };
        black_box(run(0));
        black_box(run(1));
        let mut times = [Vec::new(), Vec::new()];
        let (mut allocs, mut peaks, mut sums) = ([0u64; 2], [0u64; 2], [0u64; 2]);
        for r in 0..rounds {
            for j in 0..2 {
                let k = (r + j) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let live = LIVE.load(Ordering::Relaxed);
                PEAK.store(live, Ordering::Relaxed);
                let t0 = Instant::now();
                sums[k] = black_box(run(k));
                times[k].push(t0.elapsed().as_nanos());
                allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
                peaks[k] = peaks[k].max(PEAK.load(Ordering::Relaxed) - live);
            }
        }
        // the time vectors themselves grow outside the measured span
        for (k, tag) in ["hand", "pruv"].iter().enumerate() {
            let m = median(times[k].clone());
            println!("{{\"lane\":\"{cell}_{tag}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{},\"peak_bytes\":{},\"check\":{}}}",
                allocs[k] / rounds as u64, peaks[k], sums[k]);
        }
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
