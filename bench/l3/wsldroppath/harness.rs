#[path = "@HAND@"]
mod hand;

#[cfg(port_lane)]
#[path = "@PORT@"]
mod port;

use std::collections::hash_map::DefaultHasher;
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::hint::black_box;
use std::io::{self, BufRead, Write as _};
use std::time::Instant;

#[cfg(count_alloc)]
mod memory {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    struct Counting;
    static ALLOCS: AtomicUsize = AtomicUsize::new(0);
    static LIVE: AtomicUsize = AtomicUsize::new(0);
    static PEAK: AtomicUsize = AtomicUsize::new(0);

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    fn record(ptr: *mut u8, previous: usize, size: usize) {
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            LIVE.fetch_sub(previous, Relaxed);
            let live = LIVE.fetch_add(size, Relaxed) + size;
            PEAK.fetch_max(live, Relaxed);
        }
    }

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let ptr = unsafe { System.alloc(layout) };
            record(ptr, 0, layout.size());
            ptr
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            let ptr = unsafe { System.alloc_zeroed(layout) };
            record(ptr, 0, layout.size());
            ptr
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let grown = unsafe { System.realloc(ptr, layout, size) };
            record(grown, layout.size(), size);
            grown
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            LIVE.fetch_sub(layout.size(), Relaxed);
            unsafe { System.dealloc(ptr, layout) };
        }
    }

    pub fn reset() -> usize {
        let baseline = LIVE.load(Relaxed);
        ALLOCS.store(0, Relaxed);
        PEAK.store(baseline, Relaxed);
        baseline
    }

    pub fn result(baseline: usize) -> (usize, usize) {
        (ALLOCS.load(Relaxed), PEAK.load(Relaxed) - baseline)
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn max_rss() -> u64 {
    // getrusage(RUSAGE_SELF) reports bytes on macOS and KiB on Linux.
    use std::ffi::{c_int, c_long};
    extern "C" {
        fn getrusage(who: c_int, usage: *mut c_long) -> c_int;
    }
    let mut usage = [0 as c_long; 18];
    assert_eq!(unsafe { getrusage(0, usage.as_mut_ptr()) }, 0);
    let bytes = if cfg!(target_os = "linux") { 1024 } else { 1 };
    usage[4] as u64 * bytes
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn max_rss() -> u64 {
    0
}

fn decode(line: &str) -> String {
    assert_eq!(line.len() % 2, 0, "odd-length hex path");
    let bytes = (0..line.len()).step_by(2)
        .map(|i| u8::from_str_radix(&line[i..i + 2], 16).expect("hex byte"))
        .collect();
    String::from_utf8(bytes).expect("well-formed UTF-8 path")
}

fn write_result(writer: &mut impl io::Write, result: Option<String>) {
    if let Some(text) = result {
        let mut hex = String::with_capacity(text.len() * 2);
        for byte in text.bytes() {
            write!(&mut hex, "{byte:02x}").unwrap();
        }
        writeln!(writer, "text:{hex}").unwrap();
    } else {
        writeln!(writer, "undefined").unwrap();
    }
}

fn compare(call: impl Fn(&str) -> Option<String>, inputs: &[String]) {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for text in inputs {
        write_result(&mut out, call(text));
    }
    out.flush().unwrap();
}

fn perf(call: impl Fn(&str) -> Option<String>, inputs: &[String], rounds: usize) {
    assert!(!inputs.is_empty() && rounds > 0);
    let mut digest = DefaultHasher::new();

    #[cfg(count_alloc)]
    let baseline = memory::reset();
    let start = Instant::now();
    for _ in 0..rounds {
        for input in inputs {
            let result = black_box(call(black_box(input.as_str())));
            result.hash(&mut digest);
        }
    }
    let elapsed = start.elapsed().as_nanos();
    #[cfg(count_alloc)]
    let (allocs, peak) = memory::result(baseline);
    #[cfg(not(count_alloc))]
    let (allocs, peak) = (0, 0);

    println!(
        "{{\"elapsed_ns\":{elapsed},\"allocations\":{allocs},\"peak_heap_bytes\":{peak},\"max_rss_bytes\":{},\"digest\":{}}}",
        max_rss(), digest.finish()
    );
}

fn run(call: impl Fn(&str) -> Option<String>, mode: &str, loops: Option<String>) {
    let inputs: Vec<String> = io::stdin().lock().lines()
        .map(|line| decode(&line.unwrap()))
        .collect();
    match mode {
        "cases" => compare(call, &inputs),
        "perf" => perf(call, &inputs, loops.unwrap().parse().unwrap()),
        _ => panic!("invalid runner mode: {mode}"),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap();
    let lane = args.next().unwrap();
    let loops = args.next();
    match lane.as_str() {
        "hand" => run(hand::wsl_path, &mode, loops),
        #[cfg(port_lane)]
        "port" => run(port::wsl_path, &mode, loops),
        _ => panic!("invalid lane: {lane}"),
    }
}
