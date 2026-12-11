use leaf::advance_epoch as select;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, Read};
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

fn main() {
    let mut payload = String::new();
    io::stdin().read_to_string(&mut payload).unwrap();
    let pairs: Vec<(usize, usize)> = payload
        .lines()
        .map(|row| {
            let (a, b) = row.split_once(' ').unwrap();
            (a.parse().unwrap(), b.parse().unwrap())
        })
        .collect();
    let Some(repetitions) = std::env::args().nth(1) else {
        for (a, b) in pairs {
            println!("{}", select(a, b));
        }
        return;
    };

    let repetitions: usize = repetitions.parse().unwrap();
    let leaf = black_box(select as fn(usize, usize) -> usize);
    let mut checksum = 0_u64;
    TRACK.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..repetitions {
        for &(a, b) in &pairs {
            checksum = checksum.wrapping_add(leaf(a, b) as u64);
        }
    }
    let elapsed = start.elapsed().as_nanos();
    TRACK.store(false, Relaxed);
    let rss = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status.lines().find_map(|line| {
                line.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse::<usize>().ok()
            })
        })
        .map_or_else(|| "-".to_owned(), |kib| kib.to_string());
    println!(
        "{elapsed} {} {} {rss} {}",
        CALLS.load(Relaxed),
        PEAK.load(Relaxed),
        black_box(checksum),
    );
}
