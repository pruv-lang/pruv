use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

#[path = "@MODULE@"]
mod port;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

struct Counted;

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            PEAK.fetch_max(LIVE.fetch_add(layout.size(), Relaxed) + layout.size(), Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static HEAP: Counted = Counted;

#[no_mangle]
#[inline(never)]
pub extern "C" fn backoff_reset_leaf(delay: i64, elapsed: i64) -> i64 {
    port::delay_after_close(delay, elapsed)
}

#[no_mangle]
#[inline(never)]
pub extern "C" fn backoff_advance_leaf(delay: i64) -> i64 {
    port::advance_delay(delay)
}

fn sample<T: Copy>(fixtures: &[T], leaf: impl Fn(T) -> i64) {
    let baseline = LIVE.load(Relaxed);
    let allocations = ALLOCS.load(Relaxed);
    PEAK.store(baseline, Relaxed);

    let start = Instant::now();
    let mut checksum = 0u64;
    for _ in 0..1024 {
        for &input in fixtures {
            checksum = checksum.wrapping_add(leaf(black_box(input)) as u64);
        }
    }
    let ns = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - allocations;
    let peak = PEAK.load(Relaxed);
    println!("{ns} {allocations} {peak} {} {checksum}", peak - baseline);
}

fn main() {
    let mut state = 0x7ba21601u32;
    let mut random = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        i64::from(state)
    };

    match std::env::args().nth(1).as_deref() {
        Some("reset") => {
            let fixtures: Vec<_> = (0..32_768)
                .map(|_| (5000 + random() % 295001, random() % 240001 - 120000))
                .collect();
            sample(&fixtures, |(delay, elapsed)| backoff_reset_leaf(delay, elapsed));
        }
        Some("advance") => {
            let fixtures: Vec<_> = (0..32_768).map(|_| 5000 + random() % 295001).collect();
            sample(&fixtures, |delay| backoff_advance_leaf(delay));
        }
        _ => panic!("expected reset or advance"),
    }
}
