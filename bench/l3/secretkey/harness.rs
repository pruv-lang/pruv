#![allow(dead_code, unused_imports)]
// LMAP-BX harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots. Every entry takes `str` and
// returns bool / i64 / `Option<String>` (std on both back ends). Encodings as judge.mjs: text hex (`-` empty), bool
// 0 / 1, an `Option<String>` as `S<hex>` or `N`.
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
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn show(o: Option<String>) -> String { match o { None => "N".into(), Some(s) => format!("S{}", hx(s.as_bytes())) } }
fn b(x: bool) -> u8 { x as u8 }

macro_rules! consts {
    ($m:ident) => { format!("{}|{}|{}", $m::mcp_secret_max_bytes(), $m::mcp_oauth_secret_max_bytes(), $m::provider_key_max()) };
}
macro_rules! key {
    ($m:ident, $k:expr) => { format!("{}|{}|{}", b($m::valid_mcp_secret_key($k)), b($m::is_oauth_key($k)), b($m::screen_mcp_secret_key($k))) };
}

// C | K key | V key value | B value | P value
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => (consts!(hand), consts!(sol)),
        "K" => { let k = unhex(w[1]); (key!(hand, &k), key!(sol, &k)) }
        "V" => {
            let (k, v) = (unhex(w[1]), unhex(w[2]));
            (b(hand::valid_mcp_secret_value(&k, &v)).to_string(), b(sol::valid_mcp_secret_value(&k, &v)).to_string())
        }
        "B" => { let v = unhex(w[1]); (b(hand::has_bad_secret_char(&v)).to_string(), b(sol::has_bad_secret_char(&v)).to_string()) }
        "P" => { let v = unhex(w[1]); (show(hand::clean_provider_key(&v)), show(sol::clean_provider_key(&v))) }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// mixed keys: valid env / header keys with short and long (up to 64-unit, non-ASCII) names, bad bytes in the name,
// long ids, oauth and issue keys
fn perf_keys(count: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let ids: Vec<String> = vec!["github".into(), "server_1".into(), "my-mcp".into(), "a".into(), "linear".into(),
                               "x".repeat(64), "y".repeat(70), "bad.id".into(), "issue".into()];
    let names: Vec<String> = vec!["GITHUB_TOKEN".into(), "Authorization".into(), "X-Api-Key".into(), "결과키".into(),
                                  "😀name".into(), "n".repeat(64), "m".repeat(65), "a\tb".into(), "a/b".into(), "é".repeat(64)];
    let mut v = Vec::with_capacity(count);
    for _ in 0..count {
        let r = xs(&mut s);
        let id = &ids[(r % ids.len() as u64) as usize];
        let k = match (r >> 8) % 10 {
            0 => "issue/linear/key".to_string(),
            1 => "issue/jira/token".to_string(),
            2 => format!("{id}/oauth/token"),
            3 => format!("{id}/oauth/client-secret"),
            4 => format!("{id}/oauth/client"),
            5 | 6 => format!("{id}/header/{}", names[((r >> 16) % names.len() as u64) as usize]),
            _ => format!("{id}/env/{}", names[((r >> 16) % names.len() as u64) as usize]),
        };
        v.push(k);
    }
    v
}

// provider key values up to 4,096 units: mostly 8..128 bytes, one in 16 up to 4,096; ASCII white space around some;
// one in 4 holds a control char (C0, DEL, a C1 or U+2028) at a random spot
fn perf_values(count: usize) -> Vec<String> {
    let mut s: u64 = 0xD1B54A32D192ED03;
    let body = "sk-ant-api03-AbCdEf0123456789_-xyzQWERTYuiopASDFghjkl결과é😀";
    let chars: Vec<char> = body.chars().collect();
    let bad = ["\u{0}", "\u{1f}", "\u{7f}", "\u{85}", "\u{9f}", "\u{2028}", "\u{2029}", "\n"];
    let mut v = Vec::with_capacity(count);
    for _ in 0..count {
        let r = xs(&mut s);
        let units = if r % 16 == 0 { 1 + (r >> 8) % 4096 } else { 8 + (r >> 8) % 121 } as usize;
        let mut t = String::new();
        if (r >> 24) % 4 == 0 { t.push_str(" \t"); }
        let mut u = 0;
        while u < units {
            let c = chars[(xs(&mut s) % chars.len() as u64) as usize];
            if u + c.len_utf16() > units { break; }
            t.push(c);
            u += c.len_utf16();
        }
        if (r >> 28) % 4 == 0 {
            let at = (xs(&mut s) % (t.len() as u64 + 1)) as usize;
            let at = (0..=at).rev().find(|&i| t.is_char_boundary(i)).unwrap();
            t.insert_str(at, bad[((r >> 32) % bad.len() as u64) as usize]);
        }
        if (r >> 36) % 4 == 0 { t.push_str("\r\n "); }
        v.push(t);
    }
    v
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (count, reps) = if cell == "M" { (100usize, 1000usize) } else { (100_000usize, 1usize) };
    let keys = perf_keys(count);
    let values = perf_values(count);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("key_hand", Box::new(|| (0..reps).map(|_| keys.iter().map(|k| hand::valid_mcp_secret_key(black_box(k)) as u64).sum::<u64>()).sum())),
        ("key_pruv", Box::new(|| (0..reps).map(|_| keys.iter().map(|k| sol::valid_mcp_secret_key(black_box(k)) as u64).sum::<u64>()).sum())),
        ("clean_hand", Box::new(|| (0..reps).map(|_| values.iter().map(|v| hand::clean_provider_key(black_box(v)).map_or(0, |s| s.len() as u64 + 1)).sum::<u64>()).sum())),
        ("clean_pruv", Box::new(|| (0..reps).map(|_| values.iter().map(|v| sol::clean_provider_key(black_box(v)).map_or(0, |s| s.len() as u64 + 1)).sum::<u64>()).sum())),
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
