mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering};

// every Pruv buffer is a std::alloc block under PRUV_RUST_ALLOCATOR: the adopted results must all be freed by Rust
struct Live;
static LIVE: AtomicIsize = AtomicIsize::new(0);
unsafe impl GlobalAlloc for Live {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { LIVE.fetch_add(1, Ordering::Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(1, Ordering::Relaxed); unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static GLOBAL: Live = Live;

fn main() {
    let before = LIVE.load(Ordering::Relaxed);
    assert_eq!(sol::words(-1), None);
    assert_eq!(sol::words(0), Some(vec![]));
    let mut w = sol::words(3).unwrap();
    assert!(w.len() < w.capacity());
    w.push("host".into());
    assert_eq!(w.join(","), "word,word,word,host");
    drop(w);
    assert_eq!(sol::idx(101), None);
    assert_eq!(sol::idx(2), Some(vec![usize::MAX, usize::MAX]));
    assert_eq!(LIVE.load(Ordering::Relaxed), before);
}
