#[path = "@HAND@"]
mod hand;
@SOLUTION@
// An inout record is `sol::Gate` on rs/rust and `sol::pruv_elements::Gate` on rs/llvm, while `new_gate` returns
// `sol::Gate` on both (SPEC R-6p-15 bindings), so run.py fills @SOLGATE@ and both lanes copy the two fields.
type SolGate = @SOLGATE@;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static CUR: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
struct Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let c = CUR.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(c, Ordering::Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        CUR.fetch_sub(l.size() as u64, Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        if n >= l.size() {
            let c = CUR.fetch_add((n - l.size()) as u64, Ordering::Relaxed) + (n - l.size()) as u64;
            PEAK.fetch_max(c, Ordering::Relaxed);
        } else {
            CUR.fetch_sub((l.size() - n) as u64, Ordering::Relaxed);
        }
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;
extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
/// ru_maxrss as the OS reports it (KiB on Linux, bytes on macOS)
fn max_rss_raw() -> i64 { let mut u = [0i64; 18]; unsafe { getrusage(0, &mut u); } u[4] }

trait FromParts {
    fn from_parts(at: usize, count: i64) -> Self;
}
impl FromParts for hand::Gate {
    fn from_parts(at: usize, count: i64) -> Self {
        Self { at, count }
    }
}
@FROMSOL@

fn bits(s: &str) -> Vec<bool> {
    s.bytes().map(|b| b == b'1').collect()
}

fn cases(path: &str) {
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let (op, text) = line.split_once('|').unwrap();
        let mut answer = Vec::new();
        match op {
            "S" => {
                let new = sol::new_gate();
                let mut g = SolGate { at: new.at, count: new.count };
                let mut spoken = sol::new_ring();
                for c in text.chars() {
                    let head = if c == 'R' {
                        sol::reset(&mut g, &mut spoken[..]);
                        "-".to_string()
                    } else {
                        (sol::feed(&mut g, &mut spoken[..], c == '1') as u8).to_string()
                    };
                    let ring: String = spoken.iter().map(|v| v.to_string()).collect();
                    answer.push(format!("{head},{},{},{ring}", g.at, g.count));
                }
            }
            "W" => {
                for v in sol::run(&bits(text)).as_slice() {
                    answer.push(v.to_string());
                }
            }
            _ => panic!("Invalid case {line}"),
        }
        println!("{}", answer.join(" "));
    }
}

// smoke: `feed M` calls the entry once per frame on a long-lived gate; `run L` is one call over the whole signal.
// One lane per process (`lane` = hand | pruv) so RSS is per lane; run.py alternates the two.
fn smoke(rounds: usize, lane: &str) {
    let n = 1_000_000;
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let frames: Vec<bool> = (0..n)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % 100 < 55
        })
        .collect();

    macro_rules! lane {
        ($implementation:ident, $gate:ty) => {{
            for round in 0..rounds {
                let new = $implementation::new_gate();
                let mut g = <$gate>::from_parts(new.at, new.count);
                let mut spoken = $implementation::new_ring();
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let base = CUR.load(Ordering::Relaxed);
                PEAK.store(base, Ordering::Relaxed);
                let start = Instant::now();
                let mut hits: i64 = 0;
                for &v in black_box(&frames).iter() {
                    hits += black_box($implementation::feed(&mut g, &mut spoken[..], black_box(v))) as i64;
                }
                let feed_ns = start.elapsed().as_nanos();
                let feed_allocs = ALLOCS.load(Ordering::Relaxed) - a0;
                let feed_peak = PEAK.load(Ordering::Relaxed) - base;
                let a1 = ALLOCS.load(Ordering::Relaxed);
                PEAK.store(CUR.load(Ordering::Relaxed), Ordering::Relaxed);
                let base = CUR.load(Ordering::Relaxed);
                let start = Instant::now();
                let out = black_box($implementation::run(black_box(&frames)));
                let run_ns = start.elapsed().as_nanos();
                let run_allocs = ALLOCS.load(Ordering::Relaxed) - a1;
                let run_peak = PEAK.load(Ordering::Relaxed) - base;
                let sum = out.as_slice().iter().fold(0_i64, |s, &v| s.wrapping_mul(31).wrapping_add(v));
                println!("{{\"lane\":\"{lane}\",\"n\":\"feed M\",\"round\":{round},\"median_ns\":{feed_ns},\"allocs_per_round\":{feed_allocs},\"peak_heap_bytes\":{feed_peak},\"check\":{hits}}}");
                println!("{{\"lane\":\"{lane}\",\"n\":\"run L\",\"round\":{round},\"median_ns\":{run_ns},\"allocs_per_round\":{run_allocs},\"peak_heap_bytes\":{run_peak},\"check\":{sum}}}");
            }
        }};
    }
    if lane == "hand" { lane!(hand, hand::Gate) } else { lane!(sol, SolGate) }
    println!("{{\"lane\":\"rss_{lane}\",\"n\":\"all\",\"max_rss_raw\":{}}}", max_rss_raw());
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "smoke" => smoke(args[2].parse().unwrap(), &args[3]),
        mode => panic!("Unknown mode {mode}"),
    }
}
