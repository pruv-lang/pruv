#![allow(dead_code, unused_imports)]
// LMAP-AY / LMAP-ZP harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <bytes>` times both
// lanes. One harness serves rs/rust and rs/llvm (OUTIMPL adds the PruvText adapter for `redacted()` on rs/llvm).
// Encodings as judge.mjs: text hex (empty is -), text list L + hex items, int list `I` + decimals, bool 0 / 1. In case
// lines a text list is `-` or `k<hex>` items joined by `,`. The flat run lists of case M live only here.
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
        let now = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(now, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
impl Text for &str { fn text(&self) -> &[u8] { self.as_bytes() } }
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
fn hand_runs(v: &[i64]) -> Vec<hand::Run> { v.chunks(2).map(|p| hand::Run { start: p[0] as usize, end: p[1] as usize }).collect() }
fn sol_runs(v: &[i64]) -> Vec<sol::Run> { v.chunks(2).map(|p| sol::Run { start: p[0] as usize, end: p[1] as usize }).collect() }
fn flat_hand(v: &[hand::Run]) -> Vec<usize> { v.iter().flat_map(|r| [r.start, r.end]).collect() }
fn flat_sol(v: &[sol::Run]) -> Vec<usize> { v.iter().flat_map(|r| [r.start, r.end]).collect() }
fn i_of(v: &[usize]) -> String { "I".to_string() + &v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

// R keys escaped text | F values mark text | T pattern | M a b | G value | A known value | C |
// S keys escaped cap max buffer
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "R" => {
            let (k, e, t) = (names(w[1]), names(w[2]), unhex(w[3]));
            (hx(hand::redact_provider_keys(&t, &k, &e).as_bytes()), hx(sol::redact_provider_keys(&t, &k, &e).as_str().as_bytes()))
        }
        "F" => {
            let (v, m, t) = (names(w[1]), unhex(w[2]), unhex(w[3]));
            (hx(hand::redact_found_values(&t, &v, &m).as_bytes()), hx(sol::redact_found_values(&t, &v, &m).as_str().as_bytes()))
        }
        "S" => {
            let (k, e, t) = (names(w[1]), names(w[2]), unhex(w[5]));
            let (cap, max): (usize, usize) = (w[3].parse().unwrap(), w[4].parse().unwrap());
            (hx(hand::stderr_diagnostic_tail(&t, cap, max, &k, &e).as_bytes()),
             hx(sol::stderr_diagnostic_tail(&t, cap, max, &k, &e).as_str().as_bytes()))
        }
        "T" => { let t = unhex(w[1]); (i_of(&hand::failure_table(&t)), i_of(&sol::failure_table(&t))) }
        "M" => {
            let (a, b) = (ints_of(w[1]), ints_of(w[2]));
            (i_of(&flat_hand(&hand::merge_run_lists(&hand_runs(&a), &hand_runs(&b)))),
             i_of(&flat_sol(&sol::merge_run_lists(&sol_runs(&a), &sol_runs(&b)))))
        }
        "G" => { let v = unhex(w[1]); ((hand::redactable_value(&v) as u8).to_string(), (sol::redactable_value(&v) as u8).to_string()) }
        "A" => {
            let (k, v) = (names(w[1]), unhex(w[2]));
            let h = hand::redacted_forms(&v, &k);
            let s = sol::redacted_forms(&v, &k);
            (l_of(&h.forms) + "|" + &l_of(&h.escaped), l_of(&s.forms) + "|" + &l_of(&s.escaped))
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
    let (fa, fb) = (runs(&ha), runs(&hb));
    let (ra, rb) = (hand_runs(&fa), hand_runs(&fb));
    let (sa, sb) = (sol_runs(&fa), sol_runs(&fb));
    // stderr tail: a 64 KB buffer at its cap, 8 keys, max 500
    let buffer = perf_text(65536, &keys, &escaped);
    let cap = buffer.chars().map(char::len_utf16).sum::<usize>();
    let no_escaped: Vec<String> = Vec::new();
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("provider_hand", Box::new(|| hand::redact_provider_keys(black_box(&text), &keys, &escaped).len() as u64)),
        ("provider_pruv", Box::new(|| sol::redact_provider_keys(black_box(&text), &keys, &escaped).as_str().len() as u64)),
        ("found_hand", Box::new(|| hand::redact_found_values(black_box(&text), &values, "[가림]").len() as u64)),
        ("found_pruv", Box::new(|| sol::redact_found_values(black_box(&text), &values, "[가림]").as_str().len() as u64)),
        ("fail_hand", Box::new(|| (0..reps).map(|_| keys.iter().map(|k| hand::failure_table(black_box(k)).len() as u64).sum::<u64>()).sum())),
        ("fail_pruv", Box::new(|| (0..reps).map(|_| keys.iter().map(|k| sol::failure_table(black_box(k)).len() as u64).sum::<u64>()).sum())),
        ("merge_hand", Box::new(|| hand::merge_run_lists(black_box(&ra), &rb).len() as u64)),
        ("merge_pruv", Box::new(|| sol::merge_run_lists(black_box(&sa), &sb).len() as u64)),
        ("guard_hand", Box::new(|| (0..reps).map(|_| keys.iter().filter(|k| hand::redactable_value(black_box(k))).count() as u64).sum())),
        ("guard_pruv", Box::new(|| (0..reps).map(|_| keys.iter().filter(|k| sol::redactable_value(black_box(k))).count() as u64).sum())),
        ("tail_hand", Box::new(|| hand::stderr_diagnostic_tail(black_box(&buffer), cap, 500, &values, &no_escaped).len() as u64)),
        ("tail_pruv", Box::new(|| sol::stderr_diagnostic_tail(black_box(&buffer), cap, 500, &values, &no_escaped).as_str().len() as u64)),
    ];
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too), so neither
    // lane always runs after the other's frees or on a warmer / cooler core
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        let mut peaks = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let live0 = LIVE.load(Ordering::Relaxed);
                PEAK.store(live0, Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
                peaks[j] = peaks[j].max(PEAK.load(Ordering::Relaxed) - live0);
            }
        }
        for j in 0..2 {
            let (name, m, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{al},\"peak_bytes\":{},\"check\":{sum}}}", peaks[j]);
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
