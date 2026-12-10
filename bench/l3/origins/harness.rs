#![allow(dead_code, unused_imports)]
// LMAP-ACT harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes in
// alternation; `mem <n> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads the max RSS of
// that process). Case lines are packets that live only here. The hand takes one `Features` value, Pruv a `FeatureState`
// plus the names (LMAPPLAN199-G1, LMAPV-G1); this file maps the K row's state code to each.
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
fn grow(n: usize) { let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64; PEAK.fetch_max(now, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); grow(n); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

// An owned Pruv text result: String on rs/rust, PruvText on rs/llvm (run.py adds that impl). Perf reads tlen in
// place, so the copy in text() is not timed.
trait Out { fn text(self) -> String; fn tlen(&self) -> usize; }
impl Out for String { fn text(self) -> String { self } fn tlen(&self) -> usize { self.len() } }
@OUTIMPL@

// every text is `x` + hex (so an empty text is `x`)
fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn list(w: &str) -> Vec<String> { if w == "-" { vec![] } else { w.split(',').map(unhex).collect() } }
fn opt<T: Out>(r: Option<T>) -> String {
    match r { None => "-".to_string(), Some(s) => format!("x{}", s.text().bytes().map(|c| format!("{c:02x}")).collect::<String>()) }
}
fn hand_features(state: usize, v: &[String]) -> hand::Features<'_> {
    match state {
        0 => hand::Features::Null,
        1 => hand::Features::Missing,
        2 => hand::Features::List(v),
        _ => panic!("bad state {state}"),
    }
}
fn sol_state(state: usize) -> sol::FeatureState {
    match state {
        0 => sol::FeatureState::Null,
        1 => sol::FeatureState::Missing,
        2 => sol::FeatureState::Listed,
        _ => panic!("bad state {state}"),
    }
}

// O xhex   channelOrigin           G xhex   guestChannelOrigin      D xhex   developmentLoopbackOrigin
// K state list   hostKnowsSessionProject (state 0 null, 1 undefined, 2 list; list: comma-separated x-hex or -)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "O" => { let t = unhex(w[1]); format!("{}\t{}", opt(hand::channel_origin(&t)), opt(sol::channel_origin(&t))) }
        "G" => { let t = unhex(w[1]); format!("{}\t{}", opt(hand::guest_channel_origin(&t)), opt(sol::guest_channel_origin(&t))) }
        "D" => {
            let t = unhex(w[1]);
            format!("{}\t{}", opt(hand::development_loopback_origin(&t)), opt(sol::development_loopback_origin(&t)))
        }
        "K" => {
            let (s, v) = (w[1].parse::<usize>().unwrap(), list(w[2]));
            format!("{}\t{}", hand::host_knows_session_project(hand_features(s, &v)) as u8,
                    sol::host_knows_session_project(sol_state(s), &v) as u8)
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
fn olen<T: Out>(r: Option<T>) -> u64 { r.map(|s| s.tlen() as u64 + 1).unwrap_or(0) }

type Lane<'a> = (&'static str, Box<dyn Fn() -> u64 + 'a>);

// inputs are built once, outside the timed loop
fn lanes<'a>(it: &'a Inputs) -> Vec<Lane<'a>> {
    vec![
        ("dev_hand", Box::new(move || it.texts.iter().map(|t| olen(hand::development_loopback_origin(black_box(t)))).sum())),
        ("dev_pruv", Box::new(move || it.texts.iter().map(|t| olen(sol::development_loopback_origin(black_box(t)))).sum())),
        ("feat_hand", Box::new(move || it.feats.iter().map(|v| hand::host_knows_session_project(hand::Features::List(black_box(v))) as u64).sum())),
        ("feat_pruv", Box::new(move || it.feats.iter().map(|v| sol::host_knows_session_project(sol::FeatureState::Listed, black_box(v)) as u64).sum())),
        ("guest_hand", Box::new(move || it.texts.iter().map(|t| olen(hand::guest_channel_origin(black_box(t)))).sum())),
        ("guest_pruv", Box::new(move || it.texts.iter().map(|t| olen(sol::guest_channel_origin(black_box(t)))).sum())),
    ]
}

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let lanes = lanes(&it);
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
            let (name, m, al, s) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{s}}}");
        }
    }
}

fn mem(n: usize, lane: &str) {
    let it = inputs(n);
    let lanes = lanes(&it);
    let run = &lanes.iter().find(|l| l.0 == lane).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
