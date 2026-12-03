#![allow(dead_code, unused_imports)]
// LMAP-V harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@ (the hostKnowsSessionProject driver above the TEXT ENTRIES line) and @TXT@ (the
// three origin entries: the same file on rs/rust, a stub on rs/llvm where they wait on LG-25, so TXT_WAIT is true
// there). The hand Rust is @HAND@.
#[path = "@SOL@"] mod sol;
#[path = "@TXT@"] mod txt;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const TXT_WAIT: bool = @TXTWAIT@;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

// every text is `x` + hex (so an empty text is `x`)
fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn list(w: &str) -> Vec<String> { if w == "-" { vec![] } else { w.split(',').map(unhex).collect() } }
fn opt(r: Option<String>) -> String {
    match r { None => "-".to_string(), Some(s) => format!("x{}", s.bytes().map(|c| format!("{c:02x}")).collect::<String>()) }
}

// O xhex   channelOrigin           G xhex   guestChannelOrigin      D xhex   developmentLoopbackOrigin
// K state list   hostKnowsSessionProject driver (state 0 null, 1 undefined, 2 list; list: comma-separated x-hex or -)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let pw = |s: String| if TXT_WAIT { "wait".to_string() } else { s };
    match w[0] {
        "O" => { let t = unhex(w[1]); format!("{}\t{}", opt(hand::channel_origin(&t)), pw(opt(txt::channel_origin(&t)))) }
        "G" => { let t = unhex(w[1]); format!("{}\t{}", opt(hand::guest_channel_origin(&t)), pw(opt(txt::guest_channel_origin(&t)))) }
        "D" => {
            let t = unhex(w[1]);
            format!("{}\t{}", opt(hand::development_loopback_origin(&t)), pw(opt(txt::development_loopback_origin(&t))))
        }
        "K" => {
            let (s, v) = (w[1].parse::<i64>().unwrap(), list(w[2]));
            format!("{}\t{}", hand::host_knows_session_project_test(s, &v) as u8,
                    sol::host_knows_session_project_test(s, &v) as u8)
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// n origin texts (valid https / loopback ones and a few rejected), n feature lists of 4-12 names
struct Inputs { texts: Vec<String>, feats: Vec<Vec<String>> }

fn inputs(n: usize) -> Inputs {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let texts = ["https://Lair-Host.example.com", "  https://relay.trycloudflare.com/ ", "HTTPS://a.b.c.d.example.org:8443",
                 "https://example.com:443/", "http://localhost:3000", "http://127.0.0.1/", "http://[::1]:5173",
                 "https://user@example.com", "https://1.2.3.4", "ftp://example.com"];
    let names = ["transfer", "transfer-sessions", "settings-compare", "elicitation", "request-mode", "session-project",
                 "chat-folder", "engine-update", "app-actions", "memory-expiry"];
    let mut it = Inputs { texts: vec![], feats: vec![] };
    for _ in 0..n {
        let r = xs(&mut s);
        it.texts.push(texts[(r % 10) as usize].to_string());
        let k = 4 + ((r >> 8) % 9) as usize;
        it.feats.push((0..k).map(|j| names[((r >> (12 + 4 * j)) % 10) as usize].to_string()).collect());
    }
    it
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }
fn olen(r: Option<String>) -> u64 { r.map(|s| s.len() as u64 + 1).unwrap_or(0) }

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let itr = &it;
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("feat_hand", Box::new(|| it.feats.iter().map(|v| hand::host_knows_session_project_test(2, black_box(v)) as u64).sum())),
        ("feat_pruv", Box::new(|| it.feats.iter().map(|v| sol::host_knows_session_project_test(2, black_box(v)) as u64).sum())),
    ];
    if !TXT_WAIT {
        lanes.push(("guest_hand", Box::new(move || itr.texts.iter().map(|t| olen(hand::guest_channel_origin(black_box(t)))).sum())));
        lanes.push(("guest_pruv", Box::new(move || itr.texts.iter().map(|t| olen(txt::guest_channel_origin(black_box(t)))).sum())));
        lanes.push(("dev_hand", Box::new(move || itr.texts.iter().map(|t| olen(hand::development_loopback_origin(black_box(t)))).sum())));
        lanes.push(("dev_pruv", Box::new(move || itr.texts.iter().map(|t| olen(txt::development_loopback_origin(black_box(t)))).sum())));
    }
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
