#![allow(dead_code, unused_imports)]
// LMAP-CV harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm result type
// (`PruvOwned<u8>`). Encodings as judge.mjs: text hex (`-` empty), an optional text `N` or `S<hex>`, bool 0 / 1.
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
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".to_string() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }
fn opt<T: Text>(o: Option<T>) -> String { match o { None => "N".to_string(), Some(t) => format!("S{}", hx(t.text())) } }

// C | A name | T engine tool | S host | K key host
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => (
            format!("{}|{}|{}|{}|{}|{},{}|{}|{}|{}", hx(hand::label_prefix().text()), hx(hand::arg_prefix().text()),
                    hand::reused_count(), hand::own_count(), hx(hand::app_mcp_server().text()),
                    hx(hand::device_copy_key_at(0).text()), hx(hand::device_copy_key_at(1).text()),
                    hand::device_copy_key_count(), hand::copy_max_keys(), hand::copy_max_chars()),
            format!("{}|{}|{}|{}|{}|{},{}|{}|{}|{}", hx(sol::label_prefix().text()), hx(sol::arg_prefix().text()),
                    sol::reused_count(), sol::own_count(), hx(sol::app_mcp_server().text()),
                    hx(sol::device_copy_key_at(0).text()), hx(sol::device_copy_key_at(1).text()),
                    sol::device_copy_key_count(), sol::copy_max_keys(), sol::copy_max_chars()),
        ),
        "A" => { let n = unhex(w[1]); (opt(hand::arg_label_key(&n)), opt(sol::arg_label_key(&n))) }
        "T" => {
            let (e, t): (i64, i64) = (w[1].parse().unwrap(), w[2].parse().unwrap());
            (hx(hand::app_tool_name(e, t).text()), hx(sol::app_tool_name(e, t).text()))
        }
        "S" => { let n = unhex(w[1]); (hx(hand::host_suffix(&n).text()), hx(sol::host_suffix(&n).text())) }
        "K" => {
            let (k, n) = (unhex(w[1]), unhex(w[2]));
            ((hand::copies_to_host(&k, &n) as u8).to_string(), (sol::copies_to_host(&k, &n) as u8).to_string())
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// lookups over every table name (run.py passes the 340 names as hex lines in a file) plus 20% misses
fn label_names(n: usize, pool: &[String]) -> Vec<String> {
    let misses = ["sessionid", "toString", "__proto__", "constructor", "x", "", "folderIds2", "paneKeys", "modelz", "hostname"];
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        let r = xs(&mut s);
        if r % 5 == 0 { misses[(r / 5 % misses.len() as u64) as usize].to_string() } else { pool[(r / 5 % pool.len() as u64) as usize].clone() }
    }).collect()
}

// 64 distinct keys of `klen` bytes: a third end in `@<host>`, a third in `@<other host>` (last byte off), the rest are
// plain keys; plus the two device keys. Lookups pick from that pool by index (no 4 GB of key copies at L).
fn copy_keys(n: usize, klen: usize, host: &str) -> (Vec<String>, Vec<usize>) {
    let mut pool: Vec<String> = Vec::new();
    for i in 0..64 {
        let tail = match i % 3 { 0 => format!("@{host}"), 1 => format!("@{}x", &host[..host.len() - 1]), _ => format!(".v{i}") };
        let mut k = format!("lair-next.k{i}.");
        while k.len() + tail.len() < klen { k.push('a'); }
        k.push_str(&tail);
        pool.push(k);
    }
    pool.push("lair-next.read-aloud.v1".to_string());
    pool.push("lair-next.dictation-anywhere.v1".to_string());
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let picks = (0..n).map(|_| (xs(&mut s) % pool.len() as u64) as usize).collect();
    (pool, picks)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// M: 10,000 lookups (keys 32 bytes); L: 1,000,000 lookups (keys 4,096 bytes). The label pool comes from `names <file>`.
fn perf(rounds: usize, cell: &str, pool_file: &str) {
    let (n, klen) = if cell == "M" { (10_000usize, 32usize) } else { (1_000_000usize, 4096usize) };
    let pool: Vec<String> = std::fs::read_to_string(pool_file).unwrap().lines().map(unhex).collect();
    let ns = label_names(n, &pool);
    let host = "h7f3c2a9e";
    let (kpool, kpick) = copy_keys(n, klen, host);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("label_hand", Box::new(|| ns.iter().map(|x| hand::arg_label_key(black_box(x)).map_or(0, |s| s.text().len() as u64)).sum())),
        ("label_pruv", Box::new(|| ns.iter().map(|x| sol::arg_label_key(black_box(x)).map_or(0, |s| s.text().len() as u64)).sum())),
        ("copy_hand", Box::new(|| kpick.iter().map(|&i| hand::copies_to_host(black_box(&kpool[i]), black_box(host)) as u64).sum())),
        ("copy_pruv", Box::new(|| kpick.iter().map(|&i| sol::copies_to_host(black_box(&kpool[i]), black_box(host)) as u64).sum())),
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
        "perf" => perf(args[2].parse().unwrap(), &args[3], &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L> <names file>"),
    }
}
