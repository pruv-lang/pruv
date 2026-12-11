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
            ("probe_due", &[now, start, probe]) => (
                hand::probe_due(now, start, probe),
                solution::probe_due(now, start, probe),
            ),
            ("is_stalled", &[at, start, event, cpu, base, stall, quiet]) => (
                hand::is_stalled(at, start, event, cpu, base, stall, quiet),
                solution::is_stalled(at, start, event, cpu, base, stall, quiet),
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
    let mut state = 30901u32;
    let mut next = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(state) / 4294967296.0
    };
    match cell {
        "probe_due" => {
            let fixtures: Vec<_> = (0..8192).map(|_| {
                let start = next() * 1e9;
                (start + 1e5 + (next() - 0.5) * 1e4, start, 1e5)
            }).collect();
            match lane {
                "hand" => measure(&fixtures, |(now, start, probe)| hand::probe_due(now, start, probe)),
                "pruv" => measure(&fixtures, |(now, start, probe)| solution::probe_due(now, start, probe)),
                _ => panic!("invalid lane: {lane}"),
            }
        }
        "is_stalled" => {
            let fixtures: Vec<_> = (0..8192).map(|_| {
                let at = next() * 1e9;
                let start = at - 3e5 + (next() - 0.8) * 1e4;
                let event = at - 1.8e5 + (next() - 0.8) * 1e4;
                let base = next() * 1000.0;
                let cpu = base + 1.0 + (next() - 0.5) * 2.0;
                (at, start, event, cpu, base, 3e5, 1.8e5)
            }).collect();
            match lane {
                "hand" => measure(&fixtures, |(a, s, e, c, b, t, q)| hand::is_stalled(a, s, e, c, b, t, q)),
                "pruv" => measure(&fixtures, |(a, s, e, c, b, t, q)| solution::is_stalled(a, s, e, c, b, t, q)),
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
