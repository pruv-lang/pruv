#![allow(dead_code, unused_imports)]
// LMAP-DY harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Lists are `_` (empty) or comma-joined, texts `x` + UTF-8
// hex (README.md "Entries"); an optional text is `-` (None) or a text.
//   K engine account                      -> model_key (hex, no `x`)
//   S key                                 -> the cut at account_start (`x` hex) or `-`
//   O n id_text label_text                -> row_ok 1/0
//   L keys n_models id_text label_text known
//                                         -> load_plan codes; the host runs that lane's row_ok per key over its flags
//   F keys account                        -> forget_plan indices
//   Q before after                        -> same_list 1/0
//   A engine models_len showing           -> `<ai_source>|<saved_accounts hex>`
// load_plan / forget_plan return Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm; both are read through `as_slice()`.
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
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { hexb(s.as_bytes()) }
fn hexb(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn ints(w: &str) -> Vec<i64> { items(w).iter().map(|x| x.parse().unwrap()).collect() }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }
fn join(v: &[i64]) -> String { v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") }
fn join_texts(v: &[String]) -> String {
    if v.is_empty() { "_".into() } else { v.iter().map(|s| format!("x{}", hex(s))).collect::<Vec<_>>().join(",") }
}

// one lane's load: row_ok per key over the host flags (n_models of them per key, flattened), then load_plan
macro_rules! load {
    ($m:ident, $keys:expr, $n:expr, $id:expr, $label:expr, $known:expr) => {{
        let (n, id, label): (&[i64], &[i64], &[i64]) = ($n, $id, $label);
        let mut ok: Vec<i64> = Vec::with_capacity(n.len());
        let mut at = 0usize;
        for &c in n {
            let w = c.max(0) as usize;
            ok.push($m::row_ok(c, &id[at..at + w], &label[at..at + w]) as i64);
            at += w;
        }
        join($m::load_plan($keys, &ok, $known).as_slice())
    }};
}

macro_rules! source {
    ($m:ident, $e:expr, $len:expr, $showing:expr) => {{
        format!("{}|{}", $m::ai_source($e, $len, $showing), join_texts(&$m::saved_accounts($e, $showing)))
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "K" => {
            let e = unhex(w[1]);
            let a = if w[2] == "-" { None } else { Some(unhex(w[2])) };
            format!("{}\t{}", hexb(hand::model_key(&e, a.as_deref()).utf8()), hexb(sol::model_key(&e, &a).utf8()))
        }
        "S" => {
            let k = unhex(w[1]);
            let cut = |at: i64| if at < 0 { "-".to_string() } else { format!("x{}", hex(&k[at as usize..])) };
            format!("{}\t{}", cut(hand::account_start(&k)), cut(sol::account_start(&k)))
        }
        "O" => {
            let (n, id, label) = (w[1].parse().unwrap(), ints(w[2]), ints(w[3]));
            format!("{}\t{}", hand::row_ok(n, &id, &label) as u8, sol::row_ok(n, &id, &label) as u8)
        }
        "L" => {
            let (keys, n, id, label, known) = (texts(w[1]), ints(w[2]), ints(w[3]), ints(w[4]), texts(w[5]));
            format!("{}\t{}", load!(hand, &keys, &n, &id, &label, &known), load!(sol, &keys, &n, &id, &label, &known))
        }
        "F" => {
            let (keys, a) = (texts(w[1]), unhex(w[2]));
            format!("{}\t{}", join(hand::forget_plan(&keys, &a).as_slice()), join(sol::forget_plan(&keys, &a).as_slice()))
        }
        "Q" => {
            let (b, a) = (unhex(w[1]), unhex(w[2]));
            format!("{}\t{}", hand::same_list(&b, &a) as u8, sol::same_list(&b, &a) as u8)
        }
        "A" => {
            let (e, len, showing) = (unhex(w[1]), w[2].parse().unwrap(), texts(w[3]));
            format!("{}\t{}", source!(hand, &e, len, &showing), source!(sol, &e, len, &showing))
        }
        _ => panic!("bad case {line}"),
    }
}

// model_key's result: String on rs/rust, PruvOwned<u8> on rs/llvm (run.py fills OUTIMPL with the llvm impl)
trait Text { fn utf8(&self) -> &[u8]; }
impl Text for String { fn utf8(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(u: u64) -> String {
    let (a, b) = (u.wrapping_mul(0x9E3779B97F4A7C15), u.wrapping_mul(0xC2B2AE3D27D4EB4F));
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xffff, b >> 48, b & 0xffff_ffff_ffff)
}

// n keys over 1,000 known accounts (four engines): 1/10 default keys without ':', 1/10 accounts that are not known, the
// rest a known account; 1/50 rows not accepted. The showing list: n account keys over the four engines (1/4 `codex:`).
// row_ok codes are made before timing.
struct P { keys: Vec<String>, ok: Vec<i64>, known: Vec<String>, showing: Vec<String> }

fn data(n: usize) -> P {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let engines = ["codex", "claude", "grok", "kiro"];
    let known: Vec<String> = (0..1000u64).map(|i| format!("acc_{}", &uuid(i)[..8])).collect();
    let (mut keys, mut ok, mut showing) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n {
        let r = xs(&mut s);
        let e = engines[(r % 4) as usize];
        keys.push(match (r >> 8) % 10 {
            0 => format!("{e}-{i}"),
            1 => format!("{e}:gone_{}", &uuid(i as u64 | 1 << 40)[..8]),
            _ => format!("{e}:{}", known[((r >> 16) % 1000) as usize]),
        });
        ok.push(((r >> 40) % 50 != 0) as i64);
        let q = xs(&mut s);
        showing.push(format!("{}:{}", engines[(q % 4) as usize], known[((q >> 8) % 1000) as usize]));
    }
    P { keys, ok, known, showing }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }
fn sum(v: &[i64]) -> u64 { v.iter().map(|&i| i as u64 + 1).sum::<u64>() + v.len() as u64 * 1_000_000_007 }
fn sum_texts(v: &[String]) -> u64 { v.iter().map(|s| s.len() as u64 + 1).sum::<u64>() + v.len() as u64 * 1_000_000_007 }

fn perf(rounds: usize, n: usize) {
    let x = data(n);
    let xp = &x;
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("load_hand", Box::new(move || sum(hand::load_plan(black_box(&xp.keys), &xp.ok, &xp.known).as_slice()))),
        ("load_pruv", Box::new(move || sum(sol::load_plan(black_box(&xp.keys), &xp.ok, &xp.known).as_slice()))),
        ("saved_hand", Box::new(move || sum_texts(&hand::saved_accounts(black_box("codex"), &xp.showing)))),
        ("saved_pruv", Box::new(move || sum_texts(&sol::saved_accounts(black_box("codex"), &xp.showing)))),
    ];
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut s = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            s = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{s}}}",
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
