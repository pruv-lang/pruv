#![allow(dead_code, unused_imports)]
// LMAP-AE harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Text arrives as hex of UTF-16 code units (4 hex digits
// per unit) and goes to both sides as `&[u16]`, as is (lone surrogates included). Output forms are the judge's:
// P `none` | `s,c`; K the key; X `a,b;..`; F `s,c,start,end;..`; U `s,c;..`.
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

fn units(s: &str) -> Vec<u16> {
    (0..s.len() / 4).map(|i| u16::from_str_radix(&s[4 * i..4 * i + 4], 16).unwrap()).collect()
}
// A Pruv result vector: Vec<T> on rs/rust, PruvOwned<T> on rs/llvm (run.py adds those impls).
trait Seq<T> { fn items(&self) -> &[T]; }
impl<T> Seq<T> for Vec<T> { fn items(&self) -> &[T] { self.as_slice() } }
trait Out { fn text(self) -> String; }
impl Out for String { fn text(self) -> String { self } }
@OUTIMPL@

fn join<T>(v: &[T], f: impl Fn(&T) -> String) -> String { v.iter().map(f).collect::<Vec<_>>().join(";") }

// rs/llvm cannot build citeKey yet (LG-25, `string_push_int`): run.py then builds root.pruv without it and the Pruv
// side of K prints `wait`.
fn sol_key(s: i64, c: i64) -> String { @SOLKEY@ }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let a = |i: usize| if w.len() > i { w[i] } else { "" };
    let num = |i: usize| a(i).parse::<i64>().unwrap();
    match w[0] {
        "P" => {
            let u = units(a(1));
            let h = hand::parse_cite_key(&u).map_or("none".to_string(), |r| format!("{},{}", r.s, r.c));
            let p = sol::parse_cite_key(&u).map_or("none".to_string(), |r| format!("{},{}", r.s, r.c));
            format!("{h}|{p}")
        }
        "K" => {
            let (s, c) = (num(1), num(2));
            format!("{}|{}", hand::cite_key(hand::CiteRef { s, c }), sol_key(s, c))
        }
        "X" => {
            let u = units(a(1));
            format!("{}|{}", join(&hand::excluded_ranges(&u), |r| format!("{},{}", r.a, r.b)),
                join(sol::excluded_ranges(&u).items(), |r| format!("{},{}", r.a, r.b)))
        }
        "F" => {
            let u = units(a(1));
            format!("{}|{}", join(&hand::find_citations(&u), |h| format!("{},{},{},{}", h.s, h.c, h.start, h.end)),
                join(sol::find_citations(&u).items(), |h| format!("{},{},{},{}", h.s, h.c, h.start, h.end)))
        }
        "U" => {
            let u = units(a(1));
            format!("{}|{}", join(&hand::unique_citations(&u), |r| format!("{},{}", r.s, r.c)),
                join(sol::unique_citations(&u).items(), |r| format!("{},{}", r.s, r.c)))
        }
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf input: an answer of n units made of prose, citation groups, inline code, a fence and links.
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
const PARTS: [&str; 10] = ["The build failed on the second step ", "[S1-2] ", "[S3-4, S3-5] ", "see `code [S9-9]` ",
    "[link](http://x/y) ", "한글 설명과 😀 ", "[S12-345 , S7-1]", "\n```\n[S2-2] fenced\n```\n", "[not a cite] ", "[S1-2]\n"];

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut text: Vec<u16> = Vec::new();
    while text.len() < n {
        text.extend(PARTS[pick(&mut s, PARTS.len())].encode_utf16());
    }
    let t = &text;
    let lanes: [(&str, &dyn Fn() -> u64); 6] = [
        ("ranges_hand", &|| hand::excluded_ranges(black_box(t)).len() as u64),
        ("ranges_pruv", &|| sol::excluded_ranges(black_box(t)).items().len() as u64),
        ("find_hand", &|| hand::find_citations(black_box(t)).iter().map(|h| (h.s + h.c + h.end) as u64).sum()),
        ("find_pruv", &|| sol::find_citations(black_box(t)).items().iter().map(|h| (h.s + h.c + h.end) as u64).sum()),
        ("unique_hand", &|| hand::unique_citations(black_box(t)).iter().map(|h| (h.s * 7 + h.c) as u64).sum()),
        ("unique_pruv", &|| sol::unique_citations(black_box(t)).items().iter().map(|h| (h.s * 7 + h.c) as u64).sum()),
    ];
    for (name, f) in lanes.iter() {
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
