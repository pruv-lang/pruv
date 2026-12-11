// This caller model consumes the synthetic events emitted by the JS judge.
use probe::next_probe_delay_ms;
use std::io::{self, BufRead};

fn main() {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("smoke") {
        smoke(args.next().unwrap().parse().unwrap());
        return;
    }
    let mut lines = io::stdin().lock().lines();
    let events = lines.next().unwrap().unwrap();
    let mut failures = 0_u64;
    println!("4000");
    for event in events.bytes() {
        match event {
            b'A' => {
                println!("0 -");
                break;
            }
            b'H' => println!("0 {}", next_probe_delay_ms(failures)),
            b'F' => {
                failures += 1;
                println!("1 {}", next_probe_delay_ms(failures));
            }
            b'S' => {
                failures = 0;
                println!("1 {}", next_probe_delay_ms(failures));
            }
            _ => panic!("unexpected fixture event"),
        }
    }

    for line in lines {
        let failures: u64 = line.unwrap().parse().unwrap();
        println!("{}", next_probe_delay_ms(failures));
    }
}

// Only the timed region enables allocation accounting. The prepared inputs and
// process startup are outside that region and are represented in max RSS.
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct CountingAllocator;

static TRACK: AtomicBool = AtomicBool::new(false);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() && TRACK.load(Relaxed) {
            CALLS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if TRACK.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) };
    }
}

fn smoke(repetitions: usize) {
    let inputs: Vec<u64> = io::stdin()
        .lock()
        .lines()
        .map(|line| line.unwrap().parse().unwrap())
        .collect();
    let leaf = black_box(next_probe_delay_ms as fn(u64) -> u64);
    let mut checksum = 0;
    TRACK.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..repetitions {
        for &failures in &inputs {
            checksum += leaf(failures);
        }
    }
    let elapsed = start.elapsed().as_nanos();
    TRACK.store(false, Relaxed);
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let max_rss: usize = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    println!(
        "{} {} {} {} {}",
        elapsed,
        CALLS.load(Relaxed),
        PEAK.load(Relaxed),
        max_rss,
        black_box(checksum),
    );
}
