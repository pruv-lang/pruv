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
        assert_eq!(args.next().as_deref(), Some("web_url"));
        let corpus = ["", "http:", "http://", "https:/", "https://", "http://é",
            "https://字🙂", "HTTP://x", "file://x", " https://x"];
        let cases = (0..32_768).map(|i| corpus[(i * 19) % corpus.len()]).collect();
        smoke(cases, |url| kernel::web_url(url));
        return Ok(());
    }
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let url = decode(&line);
        writeln!(stdout, "{}", u8::from(kernel::web_url(&url)))?;
    }
    stdout.flush()
}
