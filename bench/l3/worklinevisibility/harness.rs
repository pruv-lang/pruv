#[allow(dead_code)]
#[path = "@MODULE@"]
mod kernel;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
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
static ALLOCATOR: Meter = Meter;

#[inline(never)]
fn smoke<T>(cases: Vec<T>, decide: impl Fn(&T) -> bool) {
    let baseline = LIVE.load(Relaxed);
    ALLOCS.store(0, Relaxed);
    PEAK.store(baseline, Relaxed);
    let start = Instant::now();
    let mut sum = 0u64;
    for _ in 0..128 {
        for input in black_box(&cases) {
            sum += u64::from(black_box(decide(black_box(input))));
        }
    }
    let elapsed = start.elapsed().as_nanos();
    println!("{elapsed} {} {} {sum}", ALLOCS.load(Relaxed), PEAK.load(Relaxed) - baseline);
}

fn smoke_text(length: usize) {
    let corpus: Vec<_> = (0..24usize).map(|i| {
        let prefix = ["x", "é", "字", "🙂"][i % 4].repeat(length + i % 4);
        let status = format!("{prefix}a");
        let progress = match i % 6 {
            0 => String::new(),
            1 => format!("{prefix}ac"),
            2 | 3 => format!("{prefix}b"),
            _ => format!("{prefix}a"),
        };
        (progress, status)
    }).collect();
    let cases = (0..32_768).map(|i| {
        let (progress, status) = &corpus[(i * 19) % corpus.len()];
        (progress.as_str(), status.as_str())
    }).collect();
    smoke(cases, |&(progress, status)| kernel::progress_hidden(progress, status));
}

fn decode(field: &str) -> String {
    if field == "-" {
        return String::new();
    }
    assert_eq!(field.len() % 2, 0);
    let bytes = (0..field.len()).step_by(2)
        .map(|i| u8::from_str_radix(&field[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--smoke") {
        match args.next().as_deref() {
            Some("hidden_short") => smoke_text(4),
            Some("hidden_medium") => smoke_text(64),
            Some("hidden_long") => smoke_text(512),
            Some("progress_clipped") => smoke(
                (0..32_768).map(|i| {
                    let client = (i * 37) % 1920 + 1;
                    (client + i % 3 - 1, client)
                }).collect(),
                |&(scroll, client)| kernel::progress_clipped(scroll, client),
            ),
            _ => panic!("unknown smoke entry"),
        }
        return Ok(());
    }
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_whitespace();
        let progress = decode(fields.next().unwrap());
        let status = decode(fields.next().unwrap());
        let scroll = fields.next().unwrap().parse().unwrap();
        let client = fields.next().unwrap().parse().unwrap();
        writeln!(stdout, "{} {}",
            u8::from(kernel::progress_hidden(&progress, &status)),
            u8::from(kernel::progress_clipped(scroll, client)))?;
    }
    stdout.flush()
}
