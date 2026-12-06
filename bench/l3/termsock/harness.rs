#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static CUR: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let now = CUR.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        CUR.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        if new >= l.size() {
            let now = CUR.fetch_add(new - l.size(), Ordering::Relaxed) + new - l.size();
            PEAK.fetch_max(now, Ordering::Relaxed);
        } else {
            CUR.fetch_sub(l.size() - new, Ordering::Relaxed);
        }
        System.realloc(p, l, new)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn number(words: &mut std::str::SplitAsciiWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}
fn flag(words: &mut std::str::SplitAsciiWhitespace<'_>) -> bool { number(words) != 0 }

fn unhex(value: &str) -> Vec<u8> {
    if value == "-" { return Vec::new(); }
    if let Some(rest) = value.strip_prefix('r') {
        let (bytes, count) = rest.split_once('x').unwrap();
        return unhex(bytes).repeat(count.parse().unwrap());
    }
    (0..value.len()).step_by(2).map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect()
}
fn text(words: &mut std::str::SplitAsciiWhitespace<'_>) -> String {
    String::from_utf8(unhex(words.next().unwrap())).unwrap()
}
fn buffer(words: &mut std::str::SplitAsciiWhitespace<'_>) -> String {
    let mut bytes = Vec::new();
    for word in words { bytes.extend(unhex(word)); }
    String::from_utf8(bytes).unwrap()
}
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// The host loop of onData: split frames, skip empty ones, drop on an oversized frame or remainder.
macro_rules! frames {
    ($lane:ident, $buf:expr) => {{
        let buf: &str = $buf;
        let mut from: usize = 0;
        let mut delivered: Vec<String> = Vec::new();
        let mut dropped = false;
        loop {
            let end = $lane::frame_end(buf, from);
            if end < 0 { break; }
            let end = end as usize;
            let len = end - from;
            let frame = &buf.as_bytes()[from..end];
            from = end + 1;
            if len == 0 { continue; }
            if !$lane::frame_ok(len as i64) { dropped = true; break; }
            delivered.push(if len > 256 { format!("#{len}") } else { hex(frame) });
        }
        if !dropped && !$lane::frame_ok((buf.len() - from) as i64) { dropped = true; }
        format!("{} {}", if delivered.is_empty() { "-".to_string() } else { delivered.join(",") }, u8::from(dropped))
    }};
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        let op = words.next().unwrap();
        let answer = match op {
            "path" => i64::from($lane::sock_path_ok(number(&mut words), flag(&mut words))).to_string(),
            "dir" => $lane::dir_code(flag(&mut words), flag(&mut words), number(&mut words), flag(&mut words), flag(&mut words)).to_string(),
            "sock" => $lane::socket_file_code(flag(&mut words), number(&mut words), flag(&mut words), flag(&mut words)).to_string(),
            "secret" => { let a = text(&mut words); let b = text(&mut words); i64::from($lane::secrets_match(&a, &b)).to_string() }
            "frames" => frames!($lane, &buffer(&mut words)),
            "hs" => {
                let buf = buffer(&mut words);
                let end = $lane::frame_end(&buf, 0);
                let len = if end < 0 { buf.len() as i64 } else { end };
                (if $lane::frame_ok(len) { "go" } else { "drop" }).to_string()
            }
            "hello" => $lane::hello_code(flag(&mut words), flag(&mut words), flag(&mut words), flag(&mut words), flag(&mut words)).to_string(),
            "enq" => i64::from($lane::enqueue_ok(number(&mut words), number(&mut words))).to_string(),
            "accept" => i64::from($lane::accept_ok(number(&mut words))).to_string(),
            "consts" => format!("{} {} {} {} {}", $lane::max_sock_path(true), $lane::max_sock_path(false),
                $lane::max_frame(), $lane::max_pending(), $lane::max_queue_bytes()),
            _ => panic!("unknown operation {op}"),
        };
        assert!(words.next().is_none(), "unused input in {}", $line);
        answer
    }};
}

struct Sample { ns: u128, allocs: usize, peak: usize }

fn smoke(label: &str, rounds: usize, hand: impl Fn() -> u64, pruv: impl Fn() -> u64) {
    assert_eq!(hand(), pruv(), "{label}: lanes disagree");
    let measure = |f: &dyn Fn() -> u64| {
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let c0 = CUR.load(Ordering::Relaxed);
        PEAK.store(c0, Ordering::Relaxed);
        let start = Instant::now();
        black_box(f());
        let ns = start.elapsed().as_nanos();
        Sample { ns, allocs: ALLOCS.load(Ordering::Relaxed) - a0, peak: PEAK.load(Ordering::Relaxed) - c0 }
    };
    let (mut h, mut p) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        if round % 2 == 0 { h.push(measure(&hand)); p.push(measure(&pruv)); }
        else { p.push(measure(&pruv)); h.push(measure(&hand)); }
    }
    h.sort_by_key(|s| s.ns);
    p.sort_by_key(|s| s.ns);
    let (h, p) = (&h[rounds / 2], &p[rounds / 2]);
    println!("{label}: hand={}ns pruv={}ns ratio={:.3} allocs {}/{} peak_heap {}/{} bytes",
        h.ns, p.ns, p.ns as f64 / h.ns.max(1) as f64, p.allocs, h.allocs, p.peak, h.peak);
}

fn perf(rounds: usize) {
    // 1 MiB of short frames, no empty frames.
    let mut big = String::with_capacity(1 << 20);
    let mut i = 0usize;
    while big.len() < (1 << 20) - 64 { big.push_str(&format!("{{\"t\":\"o\",\"n\":{i}}}\n")); i += 1; }
    let secret_a = "0123456789abcdef".repeat(4);
    let mut secret_b = secret_a.clone();
    secret_b.replace_range(63..64, "g");
    smoke("frame_end L (1 MiB of short frames)", rounds, || {
        let (mut from, mut sum) = (0usize, 0u64);
        loop { let e = hand::frame_end(black_box(&big), from); if e < 0 { break; } sum += e as u64; from = e as usize + 1; }
        sum
    }, || {
        let (mut from, mut sum) = (0usize, 0u64);
        loop { let e = sol::frame_end(black_box(&big), from); if e < 0 { break; } sum += e as u64; from = e as usize + 1; }
        sum
    });
    smoke("secrets_match M (64-byte secrets, 100000 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..100_000 { n += u64::from(hand::secrets_match(black_box(&secret_a), black_box(if k % 2 == 0 { &secret_a } else { &secret_b }))); }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..100_000 { n += u64::from(sol::secrets_match(black_box(&secret_a), black_box(if k % 2 == 0 { &secret_a } else { &secret_b }))); }
        n
    });
    smoke("hello_code tiny (1000000 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..1_000_000u64 { n += hand::hello_code(black_box(true), black_box(true), black_box(true), black_box(k % 3 != 0), black_box(k % 5 != 0)) as u64; }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..1_000_000u64 { n += sol::hello_code(black_box(true), black_box(true), black_box(true), black_box(k % 3 != 0), black_box(k % 5 != 0)) as u64; }
        n
    });
    smoke("dir_code tiny (1000000 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..1_000_000i64 { n += hand::dir_code(black_box(false), black_box(true), black_box(0o40700 + (k & 1) * 0o70), black_box(true), black_box(k % 7 != 0)) as u64; }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..1_000_000i64 { n += sol::dir_code(black_box(false), black_box(true), black_box(0o40700 + (k & 1) * 0o70), black_box(true), black_box(k % 7 != 0)) as u64; }
        n
    });
    smoke("enqueue_ok tiny (1000000 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..1_000_000i64 { n += u64::from(hand::enqueue_ok(black_box(k * 8), black_box(4096 + k % 64))); }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..1_000_000i64 { n += u64::from(sol::enqueue_ok(black_box(k * 8), black_box(4096 + k % 64))); }
        n
    });
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("perf") {
        perf(std::env::args().nth(2).unwrap().parse().unwrap());
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", case!(hand, line), case!(sol, line));
    }
}
