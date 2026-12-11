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

fn print_float(out: &mut impl Write, value: f64) -> io::Result<()> {
    if value.is_nan() {
        write!(out, "nan")
    } else {
        write!(out, "{:x}", value.to_bits())
    }
}

fn compare() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        match fields.as_slice() {
            ["expected_right", right, scrollbar, resizable] => {
                let (right, scrollbar) = (float(right), float(scrollbar));
                let resizable = *resizable == "1";
                print_float(&mut out, hand::expected_right(right, scrollbar, resizable))?;
                write!(out, " ")?;
                print_float(&mut out, solution::expected_right(right, scrollbar, resizable))?;
                writeln!(out)?;
            }
            ["aligned", actual, expected] => {
                let (actual, expected) = (float(actual), float(expected));
                writeln!(out, "{} {}", u8::from(hand::aligned(actual, expected)),
                    u8::from(solution::aligned(actual, expected)))?;
            }
            _ => panic!("invalid fixture: {line}"),
        }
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
    let mut state = 30802u32;
    let mut next = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(state) / 4294967296.0
    };
    match cell {
        "expected_right" => {
            let fixtures: Vec<_> = (0..8192).map(|_| {
                (next() * 3840.0, next() * 40.0, next() > 0.5)
            }).collect();
            match lane {
                "hand" => measure(&fixtures, |(r, s, m)| hand::expected_right(r, s, m)),
                "pruv" => measure(&fixtures, |(r, s, m)| solution::expected_right(r, s, m)),
                _ => panic!("invalid lane: {lane}"),
            }
        }
        "aligned" => {
            let fixtures: Vec<_> = (0..8192).map(|_| {
                let expected = next() * 3840.0;
                (expected + (next() - 0.5) * 8.0, expected)
            }).collect();
            match lane {
                "hand" => measure(&fixtures, |(a, e)| hand::aligned(a, e)),
                "pruv" => measure(&fixtures, |(a, e)| solution::aligned(a, e)),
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
