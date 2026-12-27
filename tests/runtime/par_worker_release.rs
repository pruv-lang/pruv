use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};

static LIVE: AtomicIsize = AtomicIsize::new(0);
struct Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(1, SeqCst);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        LIVE.fetch_sub(1, SeqCst);
        unsafe { System.dealloc(block, layout) }
    }
}
#[global_allocator]
static GLOBAL: Counting = Counting;

fn main() {
    let calls = |n| (0..n).for_each(|_| assert!(sol::run(10) == 10));
    calls(20);
    let before = LIVE.load(SeqCst);
    calls(200);
    let grown = LIVE.load(SeqCst) - before;
    // A leak keeps at least one block per call; thread teardown may lag by a few.
    println!("{}", if grown < 100 { "released".to_string() } else { format!("grew by {grown}") });
}
