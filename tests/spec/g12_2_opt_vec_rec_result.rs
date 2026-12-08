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
    let show = |r: Option<Vec<sol::P>>| match r { None => "None".to_string(), Some(v) => v.iter().map(|p| format!("{}:{}", p.name, p.n)).collect::<Vec<_>>().join(",") };
    let before = LIVE.load(Ordering::Relaxed);
    let rows = sol::rows().unwrap();
    assert_eq!(rows.len(), 1);
    assert!(matches!(&rows[0].note, Some(sol::Kind::Text(s)) if s == "hello"));
    assert_eq!((&rows[0].flags[..], rows[0].n), (&[true][..], 7));
    drop(rows);
    assert_eq!(LIVE.load(Ordering::Relaxed), before);
    println!("{} [{}] [{}]", show(sol::pick(-1)), show(sol::pick(0)), show(sol::pick(3)));
}
