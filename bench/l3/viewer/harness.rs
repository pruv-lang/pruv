#![allow(dead_code, unused_imports)]
// LMAP-O / LMAP-ADN harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv viewer module is @SOL@, the clock module @CLOCK@; the hand Rust is @HAND@ and @HANDCLOCK@.
// OUTIMPL adds the PruvText adapter on rs/llvm (`format` returns PruvText there).
// The number packets of the case lines are decoded here; a row outside the domain prints `bad` without calling either
// port: a viewer field that is not a whole number in 0..=2^53, a kind above 2, snapshot > unacked, or such an ms.
#[path = "@SOL@"] mod sol;
#[path = "@CLOCK@"] mod clk;
#[path = "@HAND@"] mod hand;
#[path = "@HANDCLOCK@"] mod handclk;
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
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

/// A text result: `String` (hand, rs/rust) or `PruvText` (rs/llvm).
trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn text<T: Text>(s: T) -> String { String::from_utf8(s.text().to_vec()).unwrap() }

const SAFE_LIMIT: u64 = 1 << 53;
fn whole(w: &str) -> Option<u64> { w.parse::<u64>().ok().filter(|&x| x <= SAFE_LIMIT) }

/// kind (0 window, 1 desktop, 2 phone), visible, shown, syncing (0/1), heldSize, unacked, snapshot, lastInput, attachedAt
macro_rules! decode {
    ($name:ident, $m:ident) => {
        fn $name(f: &[u64]) -> $m::Viewer {
            let kind = match f[0] { 0 => $m::Kind::Window, 1 => $m::Kind::Desktop, _ => $m::Kind::Phone };
            $m::Viewer { kind, visible: f[1] == 1, shown: f[2] == 1, syncing: f[3] == 1, held_size: f[4] as usize,
                unacked: f[5] as usize, snapshot: f[6] as usize, last_input: f[7], attached_at: f[8] }
        }
    };
}
decode!(hand_viewer, hand);
decode!(pruv_viewer, sol);

/// None outside the domain.
fn fields(w: &[&str]) -> Option<Vec<u64>> {
    let f: Vec<u64> = w.iter().map(|x| whole(x)).collect::<Option<_>>()?;
    if f[0] > 2 || f[6] > f[5] { return None; }
    Some(f)
}

// V f0..f8    capOf owed holds behind of one viewer (field order above)
// B f0..f17   better(a, b)
// F ms        format(ms), ms already floored by run.py
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let bad = || "bad|bad".to_string();
    match w[0] {
        "V" => {
            let Some(f) = fields(&w[1..]) else { return bad() };
            let (h, p) = (hand_viewer(&f), pruv_viewer(&f));
            format!("{} {} {} {}|{} {} {} {}",
                hand::cap_of(h), hand::owed(h), hand::holds(h) as u8, hand::behind(h) as u8,
                sol::cap_of(p), sol::owed(p), sol::holds(p) as u8, sol::behind(p) as u8)
        }
        "B" => {
            let (Some(a), Some(b)) = (fields(&w[1..10]), fields(&w[10..])) else { return bad() };
            format!("{}|{}", hand::better(hand_viewer(&a), hand_viewer(&b)) as u8,
                sol::better(pruv_viewer(&a), pruv_viewer(&b)) as u8)
        }
        "F" => {
            let Some(ms) = whole(w[1]) else { return bad() };
            format!("{}|{}", text(handclk::format(ms)), text(clk::format(ms)))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// n + 1 viewers around the 256 KiB boundary; times near each other so every `better` branch is taken.
fn viewer_inputs(n: usize) -> Vec<[u64; 9]> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n + 1).map(|_| {
        let r = xs(&mut s);
        let unacked = (r >> 20) % 600_000;
        let snapshot = (r >> 40) % (unacked + 1);
        [r % 3, (r >> 2) & 1, (r >> 3) & 1, (r >> 4) & 1, (r >> 5) % 600_000, unacked, snapshot,
            1_700_000_000_000 + ((r >> 8) % 4), 1_700_000_000_000 + ((r >> 11) % 4)]
    }).collect()
}

fn ms_inputs(n: usize) -> Vec<u64> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    (0..n).map(|_| xs(&mut s) % 3_600_000).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

struct Data { n: usize, h: Vec<hand::Viewer>, p: Vec<sol::Viewer>, ms: Vec<u64> }
fn data(n: usize) -> Data {
    let f = viewer_inputs(n);
    Data { n, h: f.iter().map(|x| hand_viewer(x)).collect(), p: f.iter().map(|x| pruv_viewer(x)).collect(), ms: ms_inputs(n) }
}

macro_rules! viewer_lane {
    ($m:ident, $v:ident, $n:ident) => {
        Box::new(move || {
            let mut t = 0u64;
            for i in 0..$n {
                let v = black_box($v[i]);
                t += ($m::cap_of(v) + $m::owed(v)) as u64 + $m::holds(v) as u64 + $m::behind(v) as u64;
            }
            t
        })
    };
}

fn lanes(d: &Data) -> Vec<(&'static str, Box<dyn Fn() -> u64 + '_>)> {
    let Data { n, h, p, ms } = d;
    let n = *n;
    vec![
        ("viewer_hand", viewer_lane!(hand, h, n)),
        ("viewer_pruv", viewer_lane!(sol, p, n)),
        ("better_hand", Box::new(move || (0..n).map(|i| hand::better(black_box(h[i]), black_box(h[i + 1])) as u64).sum())),
        ("better_pruv", Box::new(move || (0..n).map(|i| sol::better(black_box(p[i]), black_box(p[i + 1])) as u64).sum())),
        ("format_hand", Box::new(move || ms.iter().map(|&m| handclk::format(black_box(m)).text().len() as u64).sum())),
        ("format_pruv", Box::new(move || ms.iter().map(|&m| clk::format(black_box(m)).text().len() as u64).sum())),
    ]
}

fn perf(rounds: usize, n: usize) {
    let d = data(n);
    for (name, f) in lanes(&d).iter() {
        black_box(f());
        let mut times = Vec::new();
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"check\":{sum}}}");
    }
}

fn mem(n: usize, lane: &str) {
    let d = data(n);
    let lanes = lanes(&d);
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
