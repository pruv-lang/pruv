use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
// Counts every allocation of the driver, the bindings and the runtime: a read-only entry call allocates nothing.
struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); unsafe { System.realloc(p, l, n) } }
}
#[global_allocator]
static A: Counting = Counting;

fn main() {
    for i in 0..5 {
        let text = sol::owned(i);
        assert_eq!(text, sol::escaping(i));
        assert_eq!(sol::computed(i), text.len());
        println!("{}:{}", sol::width(i), text);
    }
    println!("{} {}", sol::find_dash(0), sol::find_dash(3));
    let before = ALLOCS.load(Ordering::Relaxed);
    let mut total = 0;
    for i in 0..300 {
        total += std::hint::black_box(sol::width(std::hint::black_box(i % 5)));
    }
    let delta = ALLOCS.load(Ordering::Relaxed) - before;
    println!("{} {}", total, delta);
}
