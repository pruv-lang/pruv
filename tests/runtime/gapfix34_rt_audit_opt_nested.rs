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
    use sol::Flag::*;
    let some = Some(vec![sol::Row { name: "a".to_string(), flags: vec![On, Off, On, On] }, sol::Row { name: String::new(), flags: vec![] }]);
    let empty: Option<Vec<sol::Row>> = Some(Vec::new());
    println!("{} {} {}", sol::first_flags(&some, 3), sol::first_flags(&empty, 3), sol::first_flags(&None, 1));
    let before = ALLOCS.load(Ordering::Relaxed);
    let mut acc = 0i64;
    for _ in 0..100 { acc += sol::first_flags(&some, 50); }
    let after = ALLOCS.load(Ordering::Relaxed);
    println!("acc {} allocs {}", acc, after - before);
}
