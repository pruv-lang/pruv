#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-DJ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n> <lane>` times one lane.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. A B line is 11 list tokens (README.md "Entries"):
// temporary host engine origin_engine origin_thread fork_end forks cli slot_end slot slot_thread; a list is `_` (empty)
// or comma-joined, texts are `x` + UTF-8 hex. An E line is `E temporary host`. bound_session_of returns Vec<i64> on
// both back ends and is read through `as_slice()`.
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

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{b:02x}")); } o }
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }
fn ints(w: &str) -> Vec<i64> { items(w).iter().map(|x| x.parse().unwrap()).collect() }
fn texts(w: &str) -> Vec<String> { items(w).iter().map(|x| unhex(x)).collect() }

struct In {
    temporary: Vec<i64>, host: Vec<i64>, engine: Vec<String>, origin_engine: Vec<String>, origin_thread: Vec<String>,
    fork_end: Vec<i64>, forks: Vec<String>, cli: Vec<String>, slot_end: Vec<i64>, slot: Vec<String>, slot_thread: Vec<String>,
}

macro_rules! call {
    ($m:ident, $f:ident, $x:expr) => {{
        let x: &In = &$x;
        $m::$f(&x.temporary, &x.host, &x.engine, &x.origin_engine, &x.origin_thread, &x.fork_end, &x.forks, &x.cli,
               &x.slot_end, &x.slot, &x.slot_thread)
    }};
}

fn show(keys: &[String], at: &[i64]) -> String {
    let k: Vec<String> = keys.iter().map(|s| hex(s)).collect();
    let a: Vec<String> = at.iter().map(|i| i.to_string()).collect();
    format!("{}|{}", k.join(","), a.join(","))
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "E" => {
            let (t, h) = (w[1] == "1", w[2] == "1");
            format!("{}\t{}", hand::excluded_from_bound(t, h) as u8, sol::excluded_from_bound(t, h) as u8)
        }
        "B" => {
            let x = In { temporary: ints(w[1]), host: ints(w[2]), engine: texts(w[3]), origin_engine: texts(w[4]),
                         origin_thread: texts(w[5]), fork_end: ints(w[6]), forks: texts(w[7]), cli: texts(w[8]),
                         slot_end: ints(w[9]), slot: texts(w[10]), slot_thread: texts(w[11]) };
            format!("{}\t{}", show(&call!(hand, bound_thread_keys, x), &call!(hand, bound_session_of, x)),
                    show(&call!(sol, bound_thread_keys, x), call!(sol, bound_session_of, x).as_slice()))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf (smoke)
// getrusage(RUSAGE_SELF): ru_maxrss is bytes on macOS and KiB on Linux.
#[repr(C)]
struct Usage { times: [i64; 4], maxrss: i64, rest: [i64; 13] }
extern "C" { fn getrusage(who: i32, usage: *mut Usage) -> i32; }
fn max_rss_bytes() -> i64 {
    let mut u = Usage { times: [0; 4], maxrss: 0, rest: [0; 13] };
    assert_eq!(unsafe { getrusage(0, &mut u) }, 0);
    if cfg!(target_os = "macos") { u.maxrss } else { u.maxrss * 1024 }
}

fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(u: u64) -> String {
    let (a, b) = (u.wrapping_mul(0x9E3779B97F4A7C15), u.wrapping_mul(0xC2B2AE3D27D4EB4F));
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xffff, b >> 48, b & 0xffff_ffff_ffff)
}

// n sessions: ~half the thread ids repeat an earlier one (ids drawn from n/2 values), forks 0..2, cli 1/2, slots 0..2
fn sessions(n: usize) -> In {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    const ENG: [&str; 3] = ["codex", "claude", "grok"];
    const SLOT: [&str; 4] = ["codex", "claude:lead", "grok", "kiro:1"];
    let m = (n as u64 / 2).max(1);
    let mut x = In { temporary: vec![], host: vec![], engine: vec![], origin_engine: vec![], origin_thread: vec![],
                     fork_end: vec![], forks: vec![], cli: vec![], slot_end: vec![], slot: vec![], slot_thread: vec![] };
    for _ in 0..n {
        let r = xs(&mut s);
        x.temporary.push((r % 20 == 0) as i64);
        x.host.push((r % 20 == 1) as i64);
        x.engine.push(ENG[((r >> 8) % 3) as usize].to_string());
        if (r >> 12) % 2 == 0 {
            x.origin_engine.push(ENG[((r >> 14) % 3) as usize].to_string());
            x.origin_thread.push(uuid(xs(&mut s) % m));
            for _ in 0..(r >> 16) % 3 { x.forks.push(uuid(xs(&mut s) % m)); }
        } else {
            x.origin_engine.push(String::new());
            x.origin_thread.push(String::new());
        }
        x.fork_end.push(x.forks.len() as i64);
        x.cli.push(if (r >> 20) % 2 == 0 { uuid(xs(&mut s) % m) } else { String::new() });
        for k in 0..(r >> 24) % 3 {
            x.slot.push(SLOT[((r >> (28 + k)) % 4) as usize].to_string());
            x.slot_thread.push(uuid(xs(&mut s) % m));
        }
        x.slot_end.push(x.slot.len() as i64);
    }
    x
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize, lane: &str) {
    let x = sessions(n);
    let xp = &x;
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("keys_hand", Box::new(move || call!(hand, bound_thread_keys, *black_box(xp)).iter().map(|k| k.len() as u64).sum())),
        ("keys_pruv", Box::new(move || call!(sol, bound_thread_keys, *black_box(xp)).iter().map(|k| k.len() as u64).sum())),
        ("at_hand", Box::new(move || call!(hand, bound_session_of, *black_box(xp)).iter().map(|&i| i as u64 + 1).sum())),
        ("at_pruv", Box::new(move || call!(sol, bound_session_of, *black_box(xp)).as_slice().iter().map(|&i| i as u64 + 1).sum())),
    ];
    for (name, f) in lanes.iter().filter(|l| l.0 == lane) {
        black_box(f());
        let mut times = Vec::with_capacity(rounds);
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let peak = PEAK.load(Ordering::Relaxed) - base;
        let rss = max_rss_bytes();
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"peak\":{peak},\"max_rss\":{rss},\"check\":{sum}}}",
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> <lane>"),
    }
}
