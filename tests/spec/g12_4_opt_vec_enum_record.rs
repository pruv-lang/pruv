use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering};

struct CountingAllocator;
static LIVE: AtomicIsize = AtomicIsize::new(0);
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() { LIVE.fetch_add(1, Ordering::Relaxed); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(1, Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn main() {
    let before = LIVE.load(Ordering::Relaxed);
    assert!(sol::rows(-1).is_none());
    let rows = sol::rows(1).unwrap();
    assert_eq!(rows.len(), 1);
    let p = &rows[0];
    assert_eq!(p.label, "p");
    assert!(matches!(&p.choices[..], [sol::Choice::Skip, sol::Choice::Ask]));
    assert!(matches!(&p.items[..], [sol::Item::Pair(true, u64::MAX), sol::Item::Count(7)]));
    drop(rows);
    assert_eq!(LIVE.load(Ordering::Relaxed), before);
    println!("ok");
}
