#![allow(dead_code, unused_imports)]
// LMAP-CG harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots; OUTIMPL adds the rs/llvm text
// result type (`PruvOwned<u8>`). Encodings as judge.mjs: a field is `~` absent, `-` '', else the hex of its UTF-8
// bytes. The host part is here: the answeredFrom string -> code map, `~` read as '' for answeredBy / answeredDevice
// (this function treats undefined and '' the same), and the rebuilt object as JSON.stringify writes it.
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

/// A text result: `String` (hand, rs/rust) or `PruvOwned<u8>` (rs/llvm).
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
// `~` (absent) and `-` are both '' for answeredBy / answeredDevice
fn text(w: &str) -> String { if w == "~" || w == "-" { String::new() } else { unhex(w) } }

// JSON.stringify of a string (valid UTF-8 has no lone surrogates)
fn js(b: &[u8]) -> String {
    let s = std::str::from_utf8(b).unwrap();
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\u{8}' => o.push_str("\\b"),
            '\u{c}' => o.push_str("\\f"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

// the host's answeredFrom -> code map, then the object rebuilt from the per-field entries (key order as the TS)
macro_rules! answered {
    ($m:ident, $from:expr, $by:expr, $dev:expr) => {{
        let f = match $from { "~" => $m::from_absent(), "6c6f63616c" => $m::from_local(), "646576696365" => $m::from_device(),
                              _ => $m::from_other() };
        let (by, dev) = (text($by), text($dev));
        let k = $m::answered_source_kind(f, &by, &dev);
        let name = js($m::answered_source_name(f, &by, &dev).bytes());
        let id = if $m::answered_source_has_device(f, &by, &dev) {
            format!(",\"deviceId\":{}", js($m::answered_source_device(f, &by, &dev).bytes()))
        } else { String::new() };
        if k == $m::kind_none() { "null".to_string() }
        else if k == $m::kind_local() { "{\"from\":\"local\"}".to_string() }
        else if k == $m::kind_device() { format!("{{\"from\":\"device\"{id},\"name\":{name}}}") }
        else if k == $m::kind_legacy() {
            format!("{{\"from\":\"legacy\",\"name\":{name}{id},\"hostText\":{}}}", $m::answered_source_host_text(f, &by, &dev))
        } else { format!("bad kind {k}") }
    }};
}

// C | A from by device
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => (format!("{},{},{},{},{},{},{},{},{}", hand::from_absent(), hand::from_local(), hand::from_device(),
                        hand::from_other(), hand::kind_none(), hand::kind_local(), hand::kind_device(), hand::kind_legacy(),
                        hex(hand::legacy_local_answer().bytes())),
                format!("{},{},{},{},{},{},{},{},{}", sol::from_absent(), sol::from_local(), sol::from_device(),
                        sol::from_other(), sol::kind_none(), sol::kind_local(), sol::kind_device(), sol::kind_legacy(),
                        hex(sol::legacy_local_answer().bytes()))),
        "A" => (answered!(hand, w[1], w[2], w[3]), answered!(sol, w[1], w[2], w[3])),
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// `n` approval records (from code, answeredBy, answeredDevice): every from code, '호스트 창' and near misses, device
// names, empty and non-empty device ids
fn records(n: usize) -> Vec<(i64, String, String)> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let bys = ["", "호스트 창", "호스트 창 ", "호스트창", "호스트 차", "iPhone 15", "Galaxy S24", "내 폰", "MacBook Pro (Dev)",
               "Pixel 9 Pro XL", "😀 tablet"];
    let devs = ["", "", "dev_7f3a9c21e0b4", "dev_00000000aaaa", "phone-1"];
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        let from = (xs(&mut s) % 4) as i64;
        let by = bys[(xs(&mut s) % bys.len() as u64) as usize].to_string();
        let dev = devs[(xs(&mut s) % devs.len() as u64) as usize].to_string();
        v.push((from, by, dev));
    }
    v
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (rs, reps) = if cell == "M" { (records(100), 2000usize) } else { (records(100_000), 2usize) };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("kind_hand", Box::new(|| (0..reps).map(|_| {
            black_box(&rs).iter().map(|(f, b, d)| hand::answered_source_kind(*f, b, d) as u64).sum::<u64>()
        }).sum())),
        ("kind_pruv", Box::new(|| (0..reps).map(|_| {
            black_box(&rs).iter().map(|(f, b, d)| sol::answered_source_kind(*f, b, d) as u64).sum::<u64>()
        }).sum())),
        ("name_hand", Box::new(|| (0..reps).map(|_| {
            black_box(&rs).iter().map(|(f, b, d)| black_box(hand::answered_source_name(*f, b, d)).bytes().len() as u64).sum::<u64>()
        }).sum())),
        ("name_pruv", Box::new(|| (0..reps).map(|_| {
            black_box(&rs).iter().map(|(f, b, d)| black_box(sol::answered_source_name(*f, b, d)).bytes().len() as u64).sum::<u64>()
        }).sum())),
    ];
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, m, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{sum}}}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
