#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, BufWriter, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct CountAlloc;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: CountAlloc = CountAlloc;

fn float(word: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(word, 16).unwrap())
}

fn compare() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (entry, args) = line.split_once(' ').unwrap();
        let args: Vec<_> = args.split_ascii_whitespace().map(float).collect();
        let (hand, generated) = match (entry, args.as_slice()) {
            ("share_eligible", &[now, started_at]) => (
                hand::share_eligible(now, started_at),
                solution::share_eligible(now, started_at),
            ),
            _ => panic!("invalid fixture: {line}"),
        };
        writeln!(out, "{} {}", u8::from(hand), u8::from(generated))?;
    }
    out.flush()
}

fn measure<T: Copy, U>(fixtures: &[T], mut call: impl FnMut(T) -> U) {
    const ROUNDS: usize = 4096;
    let allocs = ALLOCS.load(Relaxed);
    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    let start = Instant::now();
    for _ in 0..ROUNDS {
        for &fixture in fixtures {
            black_box(call(black_box(fixture)));
        }
    }
    let ns = start.elapsed().as_nanos() as f64 / (ROUNDS * fixtures.len()) as f64;
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed) - live;
    // On Linux use the exec'd process's high-water mark instead of the inherited wait4 value.
    let rss = std::fs::read_to_string("/proc/self/status").ok();
    let rss = rss.as_deref().and_then(|status| {
        status.lines().find_map(|line| line.strip_prefix("VmHWM:"))
    }).and_then(|value| value.split_ascii_whitespace().next()).unwrap_or("0");
    println!("{ns:.8} {allocs} {peak} {rss}");
}

fn smoke(lane: &str, cell: &str) {
    let mut state = 31001u32;
    let mut next = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(state) / 4294967296.0
    };
    match cell {
        "share_eligible" => {
            let fixtures: Vec<_> = (0..8192)
                .map(|_| {
                    let start = next() * 1e9;
                    (start + 1000.0 + (next() - 0.5) * 2000.0, start)
                })
                .collect();
            match lane {
                "hand" => measure(&fixtures, |(now, start)| hand::share_eligible(now, start)),
                "pruv" => measure(&fixtures, |(now, start)| solution::share_eligible(now, start)),
                _ => panic!("invalid lane: {lane}"),
            }
        }
        _ => panic!("invalid cell: {cell}"),
    }
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_] => compare(),
        [_, lane, cell] => {
            smoke(lane, cell);
            Ok(())
        }
        _ => panic!("expected no arguments or a lane and cell"),
    }
}
