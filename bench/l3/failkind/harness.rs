#![allow(dead_code, unused_imports)]
// LMAP-BK harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <class bytes> <models bytes>
// <models lines>` times both lanes. The compiled Pruv module is the SOL path, the hand Rust the HAND path. The OUTIMPL
// slot adds the rs/llvm types: `PruvOwned<u8>` text results and `SolInts`, the `Vec<i64>` input of `older`
// (`Vec<i64>` on rs/rust, `PruvOwned<i64>` on rs/llvm), built once per case / before the timed loop.
// Texts are `<hex>*<count>` runs joined by `+` (`-` for empty); outputs as judge.mjs prints them.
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
fn text_of(w: &str) -> String {
    if w == "-" { return String::new(); }
    let mut s = String::new();
    for c in w.split('+') {
        let (h, k) = c.split_once('*').unwrap();
        s.push_str(&unhex(h).repeat(k.parse().unwrap()));
    }
    s
}
/// hex up to 64 bytes, else `#<bytes>:<FNV-1a 32 hex>` (judge.mjs dig)
fn dig(b: &[u8]) -> String {
    if b.len() <= 64 { return b.iter().map(|x| format!("{x:02x}")).collect(); }
    let mut h: u32 = 0x811c9dc5;
    for &c in b { h ^= c as u32; h = h.wrapping_mul(0x01000193); }
    format!("#{}:{:08x}", b.len(), h)
}
fn ints(w: &str) -> Vec<i64> { if w == "-" { Vec::new() } else { w.split(',').map(|x| x.parse().unwrap()).collect() } }
fn b(x: bool) -> &'static str { if x { "1" } else { "0" } }
fn list<S: AsRef<str>>(v: &[S]) -> String { v.iter().map(|s| dig(s.as_ref().as_bytes())).collect::<Vec<_>>().join(",") }

macro_rules! both {
    ($w:ident, $hand:expr, $pruv:expr) => {{ let h: String = $hand; let p: String = $pruv; format!("{h}\t{p}") }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = |i: usize| text_of(w[i]);
    match w[0] {
        "CL" => {
            let (s, n) = (t(1), w[2].parse::<i64>().unwrap());
            both!(w, format!("{}|{}", b(hand::clip_truncated(&s, n)), dig(hand::clip_value(&s, n).as_bytes())),
                  format!("{}|{}", b(sol::clip_truncated(&s, n)), dig(sol::clip_value(&s, n).bytes())))
        }
        "LN" => { let s = t(1); both!(w, hand::lines(&s).to_string(), sol::lines(&s).to_string()) }
        "PT" => {
            let (has, s) = (w[1] == "1", t(2));
            let hp = if hand::plain_title_has(has, &s) { format!("S{}", dig(hand::plain_title_text(has, &s).as_bytes())) } else { "N".into() };
            let sp = if sol::plain_title_has(has, &s) { format!("S{}", dig(sol::plain_title_text(has, &s).bytes())) } else { "N".into() };
            both!(w, hp, sp)
        }
        "GF" => { let s = t(1); both!(w, hand::grok_failure_of(&s).to_string(), sol::grok_failure_of(&s).to_string()) }
        "GC" => { let s = t(1); both!(w, hand::grok_cause_of(&s).to_string(), sol::grok_cause_of(&s).to_string()) }
        "AK" => {
            let (hn, n, ha, a, web) = (w[1] == "1", t(2), w[3] == "1", t(4), w[5] == "1");
            both!(w, format!("{}|{}", hand::activity_kind(hn, &n, ha, &a, web), hand::activity_action(hn, &n, ha, &a, web)),
                  format!("{}|{}", sol::activity_kind(hn, &n, ha, &a, web), sol::activity_action(hn, &n, ha, &a, web)))
        }
        "MO" => { let s = t(1); both!(w, b(hand::model_ok(&s)).into(), b(sol::model_ok(&s)).into()) }
        "NS" => { let s = t(1); both!(w, b(hand::not_signed_in(&s)).into(), b(sol::not_signed_in(&s)).into()) }
        "LC" => { let s = t(1); both!(w, b(hand::lost_conversation(&s)).into(), b(sol::lost_conversation(&s)).into()) }
        "AF" => { let s = t(1); both!(w, hand::agy_failure_of(&s).to_string(), sol::agy_failure_of(&s).to_string()) }
        "AC" => { let s = t(1); both!(w, hand::agy_cause_of(&s).to_string(), sol::agy_cause_of(&s).to_string()) }
        "PV" => {
            let s = t(1);
            both!(w, format!("{}|{}|{}|{}", b(hand::version_has(&s)), hand::version_major(&s), hand::version_minor(&s), hand::version_patch(&s)),
                  format!("{}|{}|{}|{}", b(sol::version_has(&s)), sol::version_major(&s), sol::version_minor(&s), sol::version_patch(&s)))
        }
        "OL" => {
            let (v, m) = (ints(w[1]), ints(w[2]));
            both!(w, b(hand::older(&v, &m)).into(), b(sol::older(&sol_ints(&v), &sol_ints(&m))).into())
        }
        "PM" => {
            let s = t(1);
            both!(w, format!("{}|{}", list(&hand::parse_models_ids(&s)), list(&hand::parse_models_labels(&s))),
                  format!("{}|{}", list(&sol::parse_models_ids(&s)), list(&sol::parse_models_labels(&s))))
        }
        "MS" => {
            let (hc, code, out, err) = (w[1] == "1", w[2].parse::<i64>().unwrap(), t(3), t(4));
            both!(w, hand::models_state(hc, code, &out, &err).to_string(), sol::models_state(hc, code, &out, &err).to_string())
        }
        "CK" => {
            let (hk, k, m, lim) = (w[1] == "1", t(2), t(3), w[4] == "1");
            both!(w, hand::claude_failure_kind(hk, &k, &m, lim).to_string(), sol::claude_failure_kind(hk, &k, &m, lim).to_string())
        }
        "CC" => {
            let (hk, k, m) = (w[1] == "1", t(2), t(3));
            both!(w, hand::claude_failure_cause(hk, &k, &m).to_string(), sol::claude_failure_cause(hk, &k, &m).to_string())
        }
        x => panic!("bad case {x}"),
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

/// one hand / Pruv lane pair, timed alternately (hand round, Pruv round, ...) so drift hits both: median ns and allocs
/// per round, and a check value folded from the results
fn pair(name: &str, n: &str, rounds: usize, mut fh: impl FnMut() -> u64, mut fp: impl FnMut() -> u64) {
    let (ch, cp) = (fh(), fp());
    let (mut th, mut tp, mut ah, mut ap) = (Vec::new(), Vec::new(), 0u64, 0u64);
    for _ in 0..rounds {
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let t0 = Instant::now();
        black_box(fh());
        th.push(t0.elapsed().as_nanos());
        let a1 = ALLOCS.load(Ordering::Relaxed);
        let t1 = Instant::now();
        black_box(fp());
        tp.push(t1.elapsed().as_nanos());
        ah += a1 - a0;
        ap += ALLOCS.load(Ordering::Relaxed) - a1;
    }
    println!("{{\"lane\":\"{name}_hand\",\"n\":\"{n}\",\"median_ns\":{},\"allocs_per_round\":{},\"check\":{ch}}}", median(th), ah / rounds as u64);
    println!("{{\"lane\":\"{name}_pruv\",\"n\":\"{n}\",\"median_ns\":{},\"allocs_per_round\":{},\"check\":{cp}}}", median(tp), ap / rounds as u64);
}

/// classifier text of `n` bytes with no pattern hit: ASCII words with near-miss prefixes and an astral char
fn class_text(n: usize) -> String {
    let unit = "conversat rate-lim quota_ 4290 5x9 timed overload contex hook — sign-on 😀 api erro ";
    let mut s = String::with_capacity(n + unit.len());
    while s.len() < n { s.push_str(unit); }
    while s.len() > n { s.pop(); }
    s
}
/// `agy models` output of `n` bytes in `lines` lines: `id<TAB>label`, a duplicate id every 7th line
fn models_text(n: usize, lines: usize) -> String {
    let per = n / lines;
    let mut s = String::with_capacity(n + 64);
    for k in 0..lines {
        let id = if k % 7 == 6 { format!("model-{}", k - 1) } else { format!("model-{k}") };
        let mut line = format!("{id}\tModel {k} ");
        while line.len() + 1 < per { line.push('x'); }
        s.push_str(&line);
        s.push('\n');
    }
    s
}

fn perf(rounds: usize, nclass: usize, nmodels: usize, nlines: usize) {
    let t = class_text(nclass);
    let n = format!("{nclass}");
    pair("grokfail", &n, rounds, || hand::grok_failure_of(&t) as u64 + hand::grok_cause_of(&t) as u64,
         || sol::grok_failure_of(&t) as u64 + sol::grok_cause_of(&t) as u64);
    pair("agyfail", &n, rounds, || hand::agy_failure_of(&t) as u64 + hand::agy_cause_of(&t) as u64 + hand::lost_conversation(&t) as u64,
         || sol::agy_failure_of(&t) as u64 + sol::agy_cause_of(&t) as u64 + sol::lost_conversation(&t) as u64);
    pair("claude", &n, rounds, || hand::claude_failure_kind(false, "", &t, false) as u64 + hand::claude_failure_cause(false, "", &t) as u64,
         || sol::claude_failure_kind(false, "", &t, false) as u64 + sol::claude_failure_cause(false, "", &t) as u64);
    pair("title", &n, rounds, || hand::plain_title_text(true, &t).len() as u64 + hand::lines(&t) as u64,
         || sol::plain_title_text(true, &t).bytes().len() as u64 + sol::lines(&t) as u64);
    let m = models_text(nmodels, nlines);
    let n = format!("{nmodels}/{nlines}");
    pair("models", &n, rounds, || hand::parse_models_ids(&m).len() as u64 + hand::models_state(true, 0, &m, "") as u64,
         || sol::parse_models_ids(&m).len() as u64 + sol::models_state(true, 0, &m, "") as u64);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&a[2]).unwrap();
            let mut out = String::new();
            for line in text.lines() { out.push_str(&case(line)); out.push('\n'); }
            print!("{out}");
        }
        "perf" => perf(a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap()),
        x => panic!("bad mode {x}"),
    }
}
