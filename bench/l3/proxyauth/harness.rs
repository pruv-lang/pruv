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

trait Out { fn out(&self) -> &[u8]; }
impl Out for String { fn out(&self) -> &[u8] { self.as_bytes() } }
#[cfg(llvm)]
impl Out for sol::pruv_owned::PruvOwned<u8> { fn out(&self) -> &[u8] { self.as_slice() } }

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
    (0..value.len()).step_by(2).map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect()
}
fn text(words: &mut std::str::SplitAsciiWhitespace<'_>) -> String {
    String::from_utf8(unhex(words.next().unwrap())).unwrap()
}
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        let op = words.next().unwrap();
        let answer = match op {
            "local" => i64::from($lane::is_local_name(&text(&mut words))).to_string(),
            "ipv4" => i64::from($lane::is_ipv4(&text(&mut words))).to_string(),
            "auth" => {
                let t = text(&mut words);
                format!("{} {} {}", i64::from($lane::split_authority_ok(&t)), $lane::authority_port(&t), hex($lane::authority_host(&t).out()))
            }
            "hop" => i64::from($lane::hop_by_hop(&text(&mut words))).to_string(),
            "authz" => { let g = text(&mut words); let e = text(&mut words); i64::from($lane::auth_ok(&g, &e)).to_string() }
            "gate" => $lane::request_gate(flag(&mut words), flag(&mut words), flag(&mut words), flag(&mut words)).to_string(),
            "dport" => $lane::default_port(&text(&mut words)).to_string(),
            "reason" => { let m = text(&mut words); let c = text(&mut words); $lane::reason_pick(&m, &c).to_string() }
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
    let hosts: Vec<String> = ["localhost", "LOCALHOST.", "app.localhost", "[::1]", "[::1].", "127.0.0.1", "127.255.255.255", "128.0.0.1",
        "10.20.30.40", "example.com", "www.example.co.kr", "api.v2.internal.example.com", "  localhost  ", "[2001:db8::1]",
        "\u{d55c}\u{ae00}.example.kr", "1.2.3", "127.0.0.01", "a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.localhost"]
        .iter().map(|s| s.to_string()).collect();
    smoke("is_local_name M (IPv6 / IPv4 / dotted names, 200000 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..200_000usize { n += u64::from(hand::is_local_name(black_box(&hosts[k % hosts.len()]))); }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..200_000usize { n += u64::from(sol::is_local_name(black_box(&hosts[k % hosts.len()]))); }
        n
    });
    let targets = ["example.com:443", "[::1]:3000", "localhost:8080", "  host.internal:80  ", "bad", "a:b:80", "[]:80", "host:99999", "host:0", "[2001:db8::1]:65535"];
    smoke("split_authority_ok tiny (500000 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..500_000usize { n += u64::from(hand::split_authority_ok(black_box(targets[k % targets.len()]))); }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..500_000usize { n += u64::from(sol::split_authority_ok(black_box(targets[k % targets.len()]))); }
        n
    });
    smoke("authority_host tiny (200000 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..200_000usize { n += hand::authority_host(black_box(targets[k % targets.len()])).len() as u64; }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..200_000usize { n += sol::authority_host(black_box(targets[k % targets.len()])).out().len() as u64; }
        n
    });
    let names = ["host", "accept", "connection", "keep-alive", "content-type", "proxy-authorization", "transfer-encoding", "x-forwarded-for", "upgrade", "te", "user-agent", "cookie"];
    smoke("hop_by_hop tiny (1000000 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..1_000_000usize { n += u64::from(hand::hop_by_hop(black_box(names[k % names.len()]))); }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..1_000_000usize { n += u64::from(sol::hop_by_hop(black_box(names[k % names.len()]))); }
        n
    });
    let expected = format!("Basic {}", "bGFpcjo".repeat(5000));
    let mut wrong_tail = expected.clone();
    wrong_tail.pop();
    wrong_tail.push('!');
    smoke("auth_ok M (long headers, 35 KB, 200 calls)", rounds, || {
        let mut n = 0u64;
        for k in 0..200usize { n += u64::from(hand::auth_ok(black_box(if k % 2 == 0 { &expected } else { &wrong_tail }), black_box(&expected))); }
        n
    }, || {
        let mut n = 0u64;
        for k in 0..200usize { n += u64::from(sol::auth_ok(black_box(if k % 2 == 0 { &expected } else { &wrong_tail }), black_box(&expected))); }
        n
    });
    smoke("request_gate tiny (2000000 calls)", rounds, || {
        let mut n = 0i64;
        for k in 0..2_000_000usize { n += hand::request_gate(black_box(k % 7 != 0), black_box(k % 5 != 0), black_box(k % 3 != 0), black_box(k % 11 == 0)); }
        n as u64
    }, || {
        let mut n = 0i64;
        for k in 0..2_000_000usize { n += sol::request_gate(black_box(k % 7 != 0), black_box(k % 5 != 0), black_box(k % 3 != 0), black_box(k % 11 == 0)); }
        n as u64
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
