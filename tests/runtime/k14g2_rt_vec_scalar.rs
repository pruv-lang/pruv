use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicI64, Ordering};
// every block the driver, the bindings and the runtime (Rust allocator) allocate; live blocks must return to the start
struct Counting;
static LIVE: AtomicI64 = AtomicI64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { LIVE.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(1, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;
fn main() {
    println!("start");
    let live = LIVE.load(Ordering::Relaxed);
    run();
    println!("live {}", LIVE.load(Ordering::Relaxed) - live);
}
fn run() {
    println!("{} {} {}", sol::count_on(&vec![true, false, true, true]), sol::count_on(&Vec::new()), sol::count_on(&Vec::with_capacity(9)));
    println!("{} {}", sol::first_or(&vec![7usize, 8], 3), sol::first_or(&Vec::new(), usize::MAX));
    println!("{} {}", sol::total(&vec![5, -2, 9_000_000, 40]), sol::total(&Vec::new()));
    println!("{:?} {:?}", sol::flags(5), sol::flags(0));
    println!("{:?} {:?}", sol::upto(4), sol::upto(0));
    let mut spare = Vec::with_capacity(8);
    spare.extend_from_slice(&[1i64, 2]);
    let a = sol::add_one(spare, 3);
    println!("{:?} {}", a, a.capacity() >= 3);
    let full = vec![10i64, 20, 30];
    println!("{:?}", sol::add_one(full, 40));
    println!("{:?} {:?}", sol::add_one(Vec::new(), -1), sol::add_one(Vec::with_capacity(5), 6));
    let mut b = Vec::with_capacity(4);
    b.push(false);
    println!("{:?} {:?}", sol::add_on(b, true), sol::add_on(Vec::new(), false));
    println!("{:?} {:?}", sol::add_idx(vec![usize::MAX], 0), sol::add_idx(Vec::with_capacity(2), 9));
    let mut c: Vec<i32> = Vec::with_capacity(6);
    c.extend_from_slice(&[i32::MIN, -1, i32::MAX]);
    println!("{:?} {:?} {}", sol::back32(c), sol::back32(Vec::new()), sol::n32(&vec![1, 2]));
}
