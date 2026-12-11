#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod port;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, BufWriter, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;

#[global_allocator]
static ALLOCATOR: Meter = Meter;

static MEASURING: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn record_allocation(size: usize) {
    ALLOCATIONS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if MEASURING.load(Relaxed) && !ptr.is_null() {
            record_allocation(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc_zeroed(layout);
        if MEASURING.load(Relaxed) && !ptr.is_null() {
            record_allocation(layout.size());
        }
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, layout, size);
        if MEASURING.load(Relaxed) && !ptr.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            record_allocation(size);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if MEASURING.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        System.dealloc(ptr, layout);
    }
}

#[derive(Clone, Copy)]
struct Input {
    width: f64,
    area: f64,
}

fn decode(line: &str) -> Input {
    fn from_hex(code: &str) -> f64 {
        assert_eq!(code.len(), 16);
        f64::from_bits(u64::from_str_radix(code, 16).expect("invalid double bits"))
    }

    let (width, area) = line.split_once(' ').expect("expected two bit patterns");
    let input = Input { width: from_hex(width), area: from_hex(area) };
    assert!(input.width.is_finite() && input.area.is_finite() && input.area >= 0.0);
    input
}

fn compare() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let Input { width, area } = decode(&line?);
        writeln!(
            output,
            "{:016x} {:016x}",
            hand::clamp_width(width, area).to_bits(),
            port::clamp_width(width, area).to_bits(),
        )?;
    }
    output.flush()
}

#[inline(never)]
fn entry_control(width: f64, _area: f64) -> f64 {
    width
}

fn consume(inputs: &[Input], clamp: fn(f64, f64) -> f64) {
    for Input { width, area } in inputs {
        black_box(clamp(black_box(*width), black_box(*area)));
    }
}

fn measure(inputs: &[Input], rounds: usize, clamp: fn(f64, f64) -> f64) {
    let clamp = black_box(clamp);
    consume(inputs, clamp);
    MEASURING.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..rounds {
        consume(inputs, clamp);
    }
    let elapsed = start.elapsed();
    MEASURING.store(false, Relaxed);
    let rss_kib = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status.lines().find_map(|line| {
                let value = line.strip_prefix("VmHWM:")?.split_whitespace().next()?;
                value.parse::<usize>().ok()
            })
        })
        .unwrap_or(0);
    println!(
        "{:.6} {} {} {}",
        elapsed.as_nanos() as f64 / (rounds * inputs.len()) as f64,
        ALLOCATIONS.load(Relaxed),
        PEAK.load(Relaxed),
        rss_kib,
    );
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [lane, rounds] = args.as_slice() else {
        assert!(args.is_empty(), "expected no arguments or lane and repetitions");
        return compare();
    };
    let inputs = io::stdin().lock().lines()
        .map(|line| Ok(decode(&line?)))
        .collect::<io::Result<Vec<_>>>()?;
    let rounds = rounds.parse().expect("expected positive repetitions");
    assert!(!inputs.is_empty() && rounds > 0);
    let clamp = match lane.as_str() {
        "hand" => hand::clamp_width,
        "port" => port::clamp_width,
        "control" => entry_control,
        _ => panic!("expected hand, port or control lane"),
    };
    measure(&inputs, rounds, clamp);
    Ok(())
}
