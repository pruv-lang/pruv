#![allow(dead_code, unused_imports)]
// LMAP-B harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Strings arrive as hex of UTF-16 code units (4 hex digits
// per unit), so lone surrogates pass through unchanged.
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

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let arg = |i: usize| if w.len() > i { units(w[i]) } else { Vec::new() };
    match w[0] {
        // E 0 = not a string (None); E 1 <hex> = a string. validEffort is not ported (LMAPB-G1): pruv lane = blocked.
        "E" => {
            let u = arg(2);
            let v = if w[1] == "1" { Some(&u[..]) } else { None };
            format!("{}|blocked", hand::valid_effort(v))
        }
        "C" => {
            let (max, u) = (w[1].parse::<i64>().unwrap(), arg(2));
            format!("{}|{}", hand::clip_len_test(&u, max), sol::clip_len_test(&u, max))
        }
        "F" => {
            let u = arg(1);
            format!("{}|{}", hand::plain_file_name(&u), sol::plain_file_name(&u))
        }
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf inputs: file names (plain, reserved, unsafe, trailing dot, Hangul) and texts with surrogates.
fn perf_names(n: usize) -> Vec<Vec<u16>> {
    const NAMES: [&str; 12] = ["report-2026.pdf", "CON.txt", "lpt9", "a<b>.md", "notes. ", "사진 모음.png", "x",
        "com10.log", "Aux.backup.tar", "very long file name with spaces and dots.v2.final.docx", "a:b", "readme"];
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        NAMES[(s % NAMES.len() as u64) as usize].encode_utf16().collect()
    }).collect()
}

fn perf_text() -> Vec<u16> {
    "memory section 😀 text with emoji 한글 and plain ascii; ".repeat(64).encode_utf16().collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let names = perf_names(n);
    let text = perf_text();
    let tl = text.len() as i64;
    let lanes: [(&str, &dyn Fn() -> u64); 4] = [
        ("plain_hand", &|| names.iter().map(|x| hand::plain_file_name(black_box(x)) as u64).sum()),
        ("plain_pruv", &|| names.iter().map(|x| sol::plain_file_name(black_box(x)) as u64).sum()),
        ("clip_hand", &|| (0..n as i64).map(|i| hand::clip_len_test(black_box(&text), black_box(i % (tl + 8))) as u64).sum()),
        ("clip_pruv", &|| (0..n as i64).map(|i| sol::clip_len_test(black_box(&text), black_box(i % (tl + 8))) as u64).sum()),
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
