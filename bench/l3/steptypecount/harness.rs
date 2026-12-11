#[path = "@HAND@"]
mod hand;
#[allow(unused)]
#[path = "@SOL@"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, BufWriter, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

struct Meter;

static MEASURING: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// The runner is single-threaded. Measurement starts after input allocation
// and ends before output or fixture destruction.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if MEASURING.load(Relaxed) && !pointer.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if MEASURING.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        unsafe { System.dealloc(pointer, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn nibble(ascii: u8) -> u8 {
    match ascii {
        b'0'..=b'9' => ascii - b'0',
        b'a'..=b'f' => ascii - b'a' + 10,
        _ => panic!("non-hexadecimal input"),
    }
}

fn decode(hex: &str) -> String {
    assert_eq!(hex.len() % 2, 0);
    let bytes = hex
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| (nibble(pair[0]) << 4) | nibble(pair[1]))
        .collect();
    String::from_utf8(bytes).expect("scalar-valid input")
}

fn compare(cases: &[String]) -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for text in cases {
        writeln!(
            output,
            "{} {}",
            hand::scalar_count(text),
            solution::scalar_count(text),
        )?;
    }
    output.flush()
}

fn max_rss_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let value = status.lines().find_map(|line| line.strip_prefix("VmHWM:"))?;
    value.split_whitespace().next()?.parse().ok()
}

fn memory(cases: &[String], count: fn(&str) -> usize) {
    let before = max_rss_kib();
    MEASURING.store(true, Relaxed);
    let mut checksum = 0u64;
    for text in cases {
        checksum += black_box(count(black_box(text.as_str()))) as u64;
    }
    MEASURING.store(false, Relaxed);
    let after = max_rss_kib();
    assert_eq!(LIVE.load(Relaxed), 0, "count retained an allocation");
    println!(
        "{checksum} {} {} {} {}",
        ALLOCS.load(Relaxed),
        PEAK.load(Relaxed),
        before.unwrap_or(0),
        after.unwrap_or(0),
    );
}

fn main() -> io::Result<()> {
    let cases = io::stdin()
        .lock()
        .lines()
        .map(|line| line.map(|hex| decode(&hex)))
        .collect::<io::Result<Vec<_>>>()?;
    match std::env::args().nth(1).as_deref() {
        Some("hand-memory") => memory(&cases, hand::scalar_count),
        Some("generated-memory") => memory(&cases, solution::scalar_count),
        None => compare(&cases)?,
        Some(mode) => panic!("unknown runner mode: {mode}"),
    }
    Ok(())
}
