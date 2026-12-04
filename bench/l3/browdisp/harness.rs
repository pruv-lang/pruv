#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-EC harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cells: M = url_spans over 1 KiB, L = url_spans over 1 MiB, D = the input decision of 100,000 calls over a 20-step run).
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; OUTIMPL adds the rs/llvm result types
// (`PruvOwned<u8>`, `PruvOwned<i64>`). Encodings as judge.mjs: a text is `-` for '', else the hex of its UTF-8 bytes;
// lists are `,` joined, `-` when empty.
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

/// A text result: `&str` (hand), `String` (rs/rust) or `PruvOwned<u8>` (rs/llvm).
trait Bytes { fn utf8(&self) -> &[u8]; }
impl Bytes for String { fn utf8(&self) -> &[u8] { self.as_bytes() } }
impl Bytes for &str { fn utf8(&self) -> &[u8] { self.as_bytes() } }
/// A list result: `Vec<i64>` (hand, rs/rust) or `PruvOwned<i64>` (rs/llvm).
trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { if b.is_empty() { "-".into() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }
fn nums(s: &str) -> Vec<i64> { if s == "-" { Vec::new() } else { s.split(',').map(|x| x.parse().unwrap()).collect() } }
fn joined(v: &[i64]) -> String { if v.is_empty() { "-".into() } else { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") } }
fn bit(b: bool) -> &'static str { if b { "1" } else { "0" } }

macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        let t = if w.len() > 1 && !matches!(w[0], "H" | "C" | "O" | "Z" | "T" | "G") { unhex(w[1]) } else { String::new() };
        let n = |i: usize| -> i64 { w[i].parse().unwrap() };
        match w[0] {
            "N" => bit($m::secret_name(&t)).to_string(),
            "P" => bit($m::secret_pair(&t)).to_string(),
            "K" => $m::nested_url_kind(&t).to_string(),
            "Q" => $m::query_value_code(&t, &unhex(w[2])).to_string(),
            "H" => $m::url_hide_code(n(1), n(2), n(3), n(4)).to_string(),
            "E" => bit($m::is_evaluate(&t)).to_string(),
            "U" => joined($m::url_spans(&t).ints()),
            "S" => $m::short_name(&t).to_string(),
            "C" => bit($m::plural(n(1))).to_string(),
            "O" => hex($m::omitted_text(n(1)).utf8()),
            "I" => bit($m::detail_i18n(&t, &unhex(w[2]))).to_string(),
            "L" => $m::utf16_units(&t).to_string(),
            "X" => $m::plain_cut(&t).to_string(),
            "R" => format!("{} {}", bit($m::ref_kept(&t)), bit($m::selector_kept(&t))),
            "Z" => $m::run_step_cap(n(1)).to_string(),
            "T" => {
                let tool = unhex(w[2]);
                $m::step_tool_code(w[1] == "1", &tool, n(3)).to_string()
            }
            "G" => {
                let (keys, types) = (nums(w[2]), nums(w[3]));
                joined($m::input_forms(n(1), &keys, &types).ints())
            }
            _ => panic!("bad case {}", $line),
        }
    }};
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// `size` bytes of a browser result: page text with http(s) addresses (tails, query, user info, fragments), Korean, emoji
fn page(size: usize) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let words = [
        "the", "page", "says", "결과", "목록입니다", "😀", "(see", "https://example.test/a?token=x&b=1.", "http://u:p@h.test/x#frag)",
        "HTTPS://A.TEST/B,", "<a href=\"https://x.test/y\">", "http:/no", "httpx://no", "'https://q.test/'", "\n", "\t",
        "https://a.test/?next=//b.test/c&code=9;", "ok.", "주소:", "http://", "http://.",
    ];
    let mut out = String::new();
    while out.len() < size {
        out.push_str(words[(xs(&mut s) % words.len() as u64) as usize]);
        out.push(' ');
    }
    while out.len() > size { out.pop(); }
    out
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// The input decision of one 20-step run, as the host asks it: the run call, the step cap, then per step the tool code
// and the field forms of its args (a type step: text; a fill step: value, values, fields; a navigate step: url).
macro_rules! decide {
    ($m:ident) => {{
        let run_keys = vec![9i64];
        let run_types = vec![3i64];
        let step_keys = [vec![4i64, 0], vec![5i64, 6, 7, -1], vec![8i64]];
        let step_types = [vec![0i64, 1], vec![0i64, 3, 3, 0], vec![0i64]];
        let step_ops = [3i64, 5, 7];
        let tools = ["browser_type", "browser_fill", "browser_navigate"];
        move || -> u64 {
            let mut sum = 0u64;
            for _ in 0..100_000 {
                sum += $m::input_forms(black_box(8), black_box(&run_keys), black_box(&run_types)).ints().len() as u64;
                let steps = $m::run_step_cap(black_box(20));
                for k in 0..steps as usize {
                    let j = k % 3;
                    sum += $m::step_tool_code(black_box(true), black_box(tools[j]), black_box(4)) as u64;
                    let f = $m::input_forms(black_box(step_ops[j]), black_box(&step_keys[j]), black_box(&step_types[j]));
                    sum += f.ints().iter().sum::<i64>() as u64;
                }
            }
            sum
        }
    }};
}

fn perf(rounds: usize, cell: &str) {
    let mut lanes: Vec<(String, Box<dyn Fn() -> u64>)> = Vec::new();
    if cell == "D" {
        lanes.push(("decide_hand".into(), Box::new(decide!(hand))));
        lanes.push(("decide_pruv".into(), Box::new(decide!(sol))));
    } else {
        let (size, reps) = if cell == "M" { (1024usize, 20_000usize) } else { (1 << 20, 20usize) };
        let t: &'static str = Box::leak(page(size).into_boxed_str());
        lanes.push(("spans_hand".into(), Box::new(move || (0..reps).map(|_| hand::url_spans(black_box(t)).ints().len() as u64).sum())));
        lanes.push(("spans_pruv".into(), Box::new(move || (0..reps).map(|_| sol::url_spans(black_box(t)).ints().len() as u64).sum())));
    }
    // the hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    let mut times = [Vec::new(), Vec::new()];
    let mut allocs = [0u64, 0u64];
    let mut sums = [0u64, 0u64];
    for j in 0..2 { black_box((lanes[j].1)()); }
    for r in 0..rounds {
        for o in 0..2 {
            let j = (r + o) % 2;
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            sums[j] = black_box((lanes[j].1)());
            times[j].push(t.elapsed().as_nanos());
            allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
        }
    }
    for j in 0..2 {
        let (name, m, al, sum) = (&lanes[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{sum}}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}\t{}", case!(hand, line), case!(sol, line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L|D>"),
    }
}
