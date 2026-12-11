use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static COUNTING: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add(size: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    let bytes = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(bytes, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() && COUNTING.load(Relaxed) {
            add(layout.size());
        }
        pointer
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() && COUNTING.load(Relaxed) {
            add(layout.size());
        }
        pointer
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if COUNTING.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        unsafe { System.dealloc(pointer, layout) };
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_pointer = unsafe { System.realloc(pointer, layout, new_size) };
        if !new_pointer.is_null() && COUNTING.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
            add(new_size);
        }
        new_pointer
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

pub fn measure(calls: usize, decision: impl Fn() -> u64) {
    assert!(calls > 0);
    for _ in 0..1024 {
        black_box(decision());
    }
    let start = Instant::now();
    let mut checksum = 0u64;
    for _ in 0..calls {
        checksum = checksum.wrapping_add(black_box(decision()));
    }
    let elapsed = start.elapsed().as_nanos();

    COUNTING.store(true, Relaxed);
    black_box(decision());
    COUNTING.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0, "the call retained or lost tracked heap");
    println!("{elapsed} {} {} {checksum}", ALLOCS.load(Relaxed), PEAK.load(Relaxed));
}
