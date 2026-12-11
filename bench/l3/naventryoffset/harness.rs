// All text exchange and measurement belongs to the harness.
#[path = "@IMPL@"]
mod implementation;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = System.alloc(layout);
        if !pointer.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let total = CURRENT.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(total, Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        CURRENT.fetch_sub(layout.size(), Relaxed);
        System.dealloc(pointer, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

enum Input {
    Seek { requested: usize, base: usize, retained: usize },
    Offset { number: usize, base: usize },
}

#[inline]
fn evaluate(input: &Input) -> usize {
    match *input {
        Input::Seek { requested, base, retained } => implementation::seek_target(requested, base, retained),
        Input::Offset { number, base } => implementation::entry_offset(number, base),
    }
}

fn batch(inputs: &[Input]) {
    for input in inputs {
        black_box(evaluate(black_box(input)));
    }
}

fn main() {
    let bench = std::env::args().nth(1).as_deref() == Some("bench");
    let inputs: Vec<_> = io::stdin().lock().lines().map(|line| {
        let line = line.unwrap();
        let mut fields = line.split_ascii_whitespace();
        let operation = fields.next().unwrap();
        let mut number = || fields.next().unwrap().parse::<usize>().unwrap();
        let input = match operation {
            "S" => Input::Seek { requested: number(), base: number(), retained: number() },
            "O" => Input::Offset { number: number(), base: number() },
            _ => panic!("unknown fixture operation"),
        };
        assert!(fields.next().is_none());
        input
    }).collect();
    if !bench {
        use std::io::Write;
        let mut output = io::BufWriter::new(io::stdout().lock());
        for input in &inputs {
            writeln!(output, "{}", evaluate(input)).unwrap();
        }
        return;
    }
    batch(&inputs);
    const REPEATS: usize = 8192;
    let start_allocations = ALLOCS.load(Relaxed);
    let baseline = CURRENT.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    for _ in 0..REPEATS {
        batch(&inputs);
    }
    let elapsed = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - start_allocations;
    let heap = PEAK.load(Relaxed) - baseline;
    // Linux process high-water mark avoids carrying the Python parent's RSS into the result.
    let rss = std::fs::read_to_string("/proc/self/status").ok().and_then(|status| {
        status.lines().find(|line| line.starts_with("VmHWM:"))?
            .split_whitespace().nth(1)?.parse::<usize>().ok()
    });
    let rss = rss.map_or_else(|| "unavailable".to_owned(), |kib| kib.to_string());
    println!("{} {} {} {}", elapsed as f64 / (REPEATS * inputs.len()) as f64, allocations, heap, rss);
}
