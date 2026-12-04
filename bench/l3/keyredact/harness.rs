#![allow(dead_code, unused_imports)]
// LMAP-AY harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <bytes>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots. The OUTIMPL slot adds the rs/llvm types: results
// (`PruvOwned<u8>`, `PruvOwned<i64>`) and `SolInts`, the `Vec<i64>` param form of `merge_run_lists` (`Vec<i64>` on
// rs/rust, `PruvOwned<i64>` on rs/llvm). Encodings as judge.mjs: text hex (`-` empty), text list `L` + hex items,
// int list `I` + decimals, bool 0 / 1. In case lines a text list is `-` or `k<hex>` items joined by `,`.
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

trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
impl Text for &str { fn text(&self) -> &[u8] { self.as_bytes() } }
trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn names(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn ints_of(h: &str) -> Vec<i64> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| k.parse().unwrap()).collect()
}
fn l_of(v: &[String]) -> String { "L".to_string() + &v.iter().map(|w| hx(w.as_bytes())).collect::<Vec<_>>().join(",") }
fn i_of(v: &[i64]) -> String { "I".to_string() + &v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

// R keys escaped text | F values mark text | T pattern | M a b | G value | A known value | C
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "R" => {
            let (k, e, t) = (names(w[1]), names(w[2]), unhex(w[3]));
            (hx(hand::redact_provider_keys(&t, &k, &e).text()), hx(sol::redact_provider_keys(&t, &k, &e).text()))
        }
        "F" => {
            let (v, m, t) = (names(w[1]), unhex(w[2]), unhex(w[3]));
            (hx(hand::redact_found_values(&t, &v, &m).text()), hx(sol::redact_found_values(&t, &v, &m).text()))
        }
        "T" => { let t = unhex(w[1]); (i_of(&hand::failure_table(&t)), i_of(sol::failure_table(&t).ints())) }
        "M" => {
            let (a, b) = (ints_of(w[1]), ints_of(w[2]));
            (i_of(&hand::merge_run_lists(&a, &b)), i_of(sol::merge_run_lists(&sol_ints(&a), &sol_ints(&b)).ints()))
        }
        "G" => { let v = unhex(w[1]); ((hand::redactable_value(&v) as u8).to_string(), (sol::redactable_value(&v) as u8).to_string()) }
        "A" => {
            let (k, v) = (names(w[1]), unhex(w[2]));
            (l_of(&hand::redacted_new_forms(&v, &k)) + "|" + &l_of(&hand::redacted_new_escaped(&v, &k)),
             l_of(&sol::redacted_new_forms(&v, &k)) + "|" + &l_of(&sol::redacted_new_escaped(&v, &k)))
        }
        "C" => (format!("{}|{}", hand::max_redacted_value(), hx(hand::redacted().text())),
                format!("{}|{}", sol::max_redacted_value(), hx(sol::redacted().text()))),
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const ALPHA: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789-_";

// 64 keys of 20..60 bytes; keys 8..16 start with the last 8 bytes of key k-8 (shared prefix / suffix), keys 56..63
// hold a `"` (they have an escaped form)
fn perf_keys() -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut keys: Vec<String> = Vec::new();
    for k in 0..64 {
        let n = 20 + (xs(&mut s) % 41) as usize;
        let mut t = String::new();
        if (8..16).contains(&k) {
            let prev: &String = &keys[k - 8];
            t.push_str(&prev[prev.len() - 8..]);
        }
        while t.len() < n { t.push(ALPHA[(xs(&mut s) % ALPHA.len() as u64) as usize] as char); }
        if k >= 56 { t.replace_range(n / 2..n / 2 + 1, "\""); }
        keys.push(t);
    }
    keys
}

// filler text (ASCII words, some Hangul) with a key or its escaped form every ~160 bytes; every 4th insertion is a
// pair that overlaps (key k then key k+8 from its last 8 bytes) and every 16th is the same key twice touching
fn perf_text(n: usize, keys: &[String], escaped: &[String]) -> String {
    let mut s: u64 = 0xD1B54A32D192ED03;
    let mut t = String::with_capacity(n + 128);
    while t.len() < n {
        let r = xs(&mut s);
        let fill = 40 + (r % 200) as usize;
        for _ in 0..fill / 8 { t.push_str(["lorem ", "ipsum ", "글자 ", "key=", "{\"v\":", "\n"][(xs(&mut s) % 6) as usize]); }
        let k = (xs(&mut s) % 64) as usize;
        if k >= 56 && xs(&mut s) % 2 == 0 {
            t.push_str(&escaped[k - 56]);
        } else if r % 4 == 0 && k < 8 {
            t.push_str(&keys[k]);
            t.push_str(&keys[k + 8][8..]);
        } else if r % 16 == 1 {
            t.push_str(&keys[k]);
            t.push_str(&keys[k]);
        } else {
            t.push_str(&keys[k]);
        }
    }
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let keys = perf_keys();
    let escaped: Vec<String> = keys[56..].iter().map(|k| k.replace('"', "\\\"")).collect();
    let text = perf_text(n, &keys, &escaped);
    let values: Vec<String> = keys[0..8].to_vec();
    let reps = (n / 4096).max(1);
    let ha = hand::redact_found_values(&text, &keys[0..32], "#");
    let hb = hand::redact_found_values(&text, &keys[32..64], "#");
    // two run lists over the text: the runs of keys 0..32 and of keys 32..64, read back as their bytes' offsets
    let runs = |t: &str| -> Vec<i64> {
        let b = t.as_bytes();
        let mut v = Vec::new();
        let (mut i, mut j) = (0usize, 0usize);
        while i < b.len() { if b[i] == b'#' { v.push(j as i64); v.push(j as i64 + 1); } i += 1; j += 1; }
        v
    };
    let (ra, rb) = (runs(&ha), runs(&hb));
    let (sa, sb) = (sol_ints(&ra), sol_ints(&rb));
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("provider_hand", Box::new(|| hand::redact_provider_keys(black_box(&text), &keys, &escaped).len() as u64)),
        ("provider_pruv", Box::new(|| sol::redact_provider_keys(black_box(&text), &keys, &escaped).text().len() as u64)),
        ("found_hand", Box::new(|| hand::redact_found_values(black_box(&text), &values, "[가림]").len() as u64)),
        ("found_pruv", Box::new(|| sol::redact_found_values(black_box(&text), &values, "[가림]").text().len() as u64)),
        ("fail_hand", Box::new(|| (0..reps).map(|_| keys.iter().map(|k| hand::failure_table(black_box(k)).len() as u64).sum::<u64>()).sum())),
        ("fail_pruv", Box::new(|| (0..reps).map(|_| keys.iter().map(|k| sol::failure_table(black_box(k)).ints().len() as u64).sum::<u64>()).sum())),
        ("merge_hand", Box::new(|| hand::merge_run_lists(black_box(&ra), &rb).len() as u64)),
        ("merge_pruv", Box::new(|| sol::merge_run_lists(black_box(&sa), &sb).ints().len() as u64)),
        ("guard_hand", Box::new(|| (0..reps).map(|_| keys.iter().filter(|k| hand::redactable_value(black_box(k))).count() as u64).sum())),
        ("guard_pruv", Box::new(|| (0..reps).map(|_| keys.iter().filter(|k| sol::redactable_value(black_box(k))).count() as u64).sum())),
    ];
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too), so neither
    // lane always runs after the other's frees or on a warmer / cooler core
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
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{sum}}}");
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <bytes>"),
    }
}
