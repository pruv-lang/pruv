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
        let (entry, args) = line.split_once(' ').unwrap();
        let args: Vec<_> = args.split_ascii_whitespace().map(float).collect();
        match (entry, args.as_slice()) {
            ("displacement", &[il, ir, iw, bl, br, bw]) => {
                print_float(&mut out, hand::displacement(il, ir, iw, bl, br, bw))?;
                write!(out, " ")?;
                print_float(&mut out, solution::displacement(il, ir, iw, bl, br, bw))?;
                writeln!(out)?;
            }
            ("should_scroll", &[delta]) => {
                writeln!(
                    out, "{} {}", u8::from(hand::should_scroll(delta)),
                    u8::from(solution::should_scroll(delta)),
                )?;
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
    let mut state = 30902u32;
    let mut next = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(state) / 4294967296.0
    };
    match cell {
        "displacement" => {
            let fixtures: Vec<_> = (0..8192).map(|_| {
                let left = next() * 256.0;
                let width = 60.0 + next() * 240.0;
                let item_left = left + (next() - 0.4) * 120.0;
                let item_width = 40.0 + next() * 240.0;
                (item_left, item_left + item_width, item_width, left, left + width, width)
            }).collect();
            match lane {
                "hand" => measure(&fixtures, |(il, ir, iw, bl, br, bw)| hand::displacement(il, ir, iw, bl, br, bw)),
                "pruv" => measure(&fixtures, |(il, ir, iw, bl, br, bw)| solution::displacement(il, ir, iw, bl, br, bw)),
                _ => panic!("invalid lane: {lane}"),
            }
        }
        "should_scroll" => {
            let fixtures: Vec<_> = (0..8192).map(|_| (next() - 0.5) * 8.0).collect();
            match lane {
                "hand" => measure(&fixtures, hand::should_scroll),
                "pruv" => measure(&fixtures, solution::should_scroll),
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
