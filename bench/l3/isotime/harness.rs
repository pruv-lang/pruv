#![allow(dead_code, unused_imports)]
// LG-TIME-F harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <calls>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. The `String` result of iso_text is a `String` on
// rs/rust and a `PruvOwned<u8>` (UTF-8 bytes) on rs/llvm, so run.py fills the OUTIMPL slot with the llvm impl.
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

// The text result on a lane, as bytes.
trait Txt { fn utf8(&self) -> &[u8]; }
impl Txt for String { fn utf8(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    // `0 -` is unset (None), `1 <hex>` a set text
    fn opt_text(&mut self) -> Option<String> { let set = self.int() != 0; let raw = unhex(self.next()); if set { Some(raw) } else { None } }
    fn opt_int(&mut self) -> Option<i64> { let set = self.int() != 0; let v = self.int(); if set { Some(v) } else { None } }
}

fn show_opt(v: Option<i64>) -> String { match v { None => "-".to_string(), Some(v) => v.to_string() } }

// One case on one lane. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "C" => $m::reset_near_ms().to_string(),
            "I" => {
                let ms = t.int();
                let s = $m::iso_text(ms);
                let text = std::str::from_utf8(s.utf8()).unwrap().to_string();
                format!("{}|{}", text, show_opt($m::iso_parse(&text)))
            }
            "Q" => show_opt($m::iso_parse(&unhex(t.next()))),
            "A" => {
                let text = unhex(t.next());
                let minutes = t.opt_int();
                let now = t.int();
                (($m::evidence_alive(&text, minutes, now)) as i64).to_string()
            }
            "N" => {
                let at = t.opt_text();
                let now = t.int();
                (($m::reset_is_near(&at, now)) as i64).to_string()
            }
            "B" => {
                let active = t.int();
                let since = t.opt_text();
                let now = t.int();
                $m::budget_shown_minutes(active, &since, now).to_string()
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// `calls` instants spread over 0000..9999 (an LCG) and their texts: three in four `...Z` (24 bytes), one in four with a
// `+09:00` offset (29 bytes, the same instant).
struct Inputs { ms: Vec<i64>, texts: Vec<String> }
fn inputs(calls: usize) -> Inputs {
    let (lo, hi) = (-62_167_219_200_000i64, 253_402_300_799_999i64);
    let span = (hi - lo + 1) as u64;
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    let ms: Vec<i64> = (0..calls).map(|_| {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        lo + ((x >> 11) % span) as i64
    }).collect();
    let texts = ms.iter().enumerate().map(|(k, &v)| {
        if k % 4 == 3 && v + 32_400_000 <= hi {
            let s = hand::iso_text(v + 32_400_000);
            format!("{}+09:00", &s[..23])
        } else {
            hand::iso_text(v)
        }
    }).collect();
    Inputs { ms, texts }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $inp:expr, $tag:literal) => {{
        let inp: &'static Inputs = $inp;
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("iso_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for &ms in inp.ms.iter() {
                    let s = $m::iso_text(black_box(ms));
                    let b = s.utf8();
                    sum += b.len() as u64 + b[3] as u64 + b[22] as u64;
                }
                sum
            })),
            (format!("parse_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for t in inp.texts.iter() {
                    sum = sum.wrapping_add($m::iso_parse(black_box(t.as_str())).unwrap_or(0) as u64);
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, calls: usize) {
    let inp: &'static Inputs = Box::leak(Box::new(inputs(calls)));
    // hand and Pruv alternate: iso_hand, iso_pruv, parse_hand, parse_pruv
    let all: Vec<_> = lanes!(hand, inp, "hand").into_iter().zip(lanes!(sol, inp, "pruv")).flat_map(|(h, p)| [h, p]).collect();
    for (name, f) in all.iter() {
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
        println!("{{\"lane\":\"{name}\",\"n\":\"{calls}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / calls as f64);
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <calls>"),
    }
}
