use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
// Every block the driver, the bindings and the runtime (Rust allocator) allocate, with its layout: live blocks must
// return to the start, and every dealloc / realloc must name the size and alignment the block was allocated with.
struct Checking;
static LIVE: AtomicI64 = AtomicI64::new(0);
static BAD: AtomicUsize = AtomicUsize::new(0);
const N: usize = 1024;
static TAB: [[AtomicUsize; 3]; N] = [const { [AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0)] }; N];
fn rec(p: *mut u8, l: Layout) {
    for e in TAB.iter() {
        if e[0].compare_exchange(0, p as usize, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
            e[1].store(l.size(), Ordering::Relaxed);
            e[2].store(l.align(), Ordering::Relaxed);
            return;
        }
    }
    BAD.fetch_add(1, Ordering::Relaxed);
}
fn chk(p: *mut u8, l: Layout) {
    for e in TAB.iter() {
        if e[0].load(Ordering::Relaxed) == p as usize {
            if e[1].load(Ordering::Relaxed) != l.size() || e[2].load(Ordering::Relaxed) != l.align() { BAD.fetch_add(1, Ordering::Relaxed); }
            e[0].store(0, Ordering::Relaxed);
            return;
        }
    }
    BAD.fetch_add(1, Ordering::Relaxed);
}
unsafe impl GlobalAlloc for Checking {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { LIVE.fetch_add(1, Ordering::Relaxed); let p = unsafe { System.alloc(l) }; rec(p, l); p }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(1, Ordering::Relaxed); chk(p, l); unsafe { System.dealloc(p, l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        chk(p, l);
        let q = unsafe { System.realloc(p, l, n) };
        rec(q, unsafe { Layout::from_size_align_unchecked(n, l.align()) });
        q
    }
}
#[global_allocator]
static A: Checking = Checking;
fn main() {
    println!("start");
    let live = LIVE.load(Ordering::Relaxed);
    run();
    println!("live {} bad {}", LIVE.load(Ordering::Relaxed) - live, BAD.load(Ordering::Relaxed));
}
fn spare<T: Copy>(cap: usize, xs: &[T]) -> Vec<T> {
    let mut v = Vec::with_capacity(cap);
    v.extend_from_slice(xs);
    v
}
fn run() {
    println!("{} {} {}", sol::count_on(&vec![true, false, true, true]), sol::count_on(&Vec::new()), sol::count_on(&spare(9, &[true])));
    println!("{} {} {}", sol::first_or(&vec![7usize, 8], 3), sol::first_or(&Vec::new(), usize::MAX), sol::first_or(&spare(6, &[4usize]), 0));
    println!("{} {} {}", sol::total(&vec![5, -2, 9_000_000, 40]), sol::total(&Vec::new()), sol::total(&spare(7, &[1i64, 2])));
    println!("{:?} {:?}", sol::flags(5), sol::flags(0));
    println!("{:?} {:?}", sol::upto(4), sol::upto(0));
    let a = sol::add_one(spare(8, &[1i64, 2]), 3);
    println!("{:?} {}", a, a.capacity());
    let full = vec![10i64, 20, 30];
    println!("{:?}", sol::add_one(full, 40));
    let e = sol::add_one(Vec::with_capacity(5), 6);
    println!("{:?} {:?} {}", sol::add_one(Vec::new(), -1), e, e.capacity());
    let b = sol::add_on(spare(4, &[false]), true);
    println!("{:?} {} {:?}", b, b.capacity(), sol::add_on(Vec::new(), false));
    let c = sol::add_idx(Vec::with_capacity(2), 9);
    println!("{:?} {:?} {}", sol::add_idx(vec![usize::MAX], 0), c, c.capacity());
    let d = sol::back32(spare(6, &[i32::MIN, -1, i32::MAX]));
    println!("{:?} {} {:?} {} {} {}", d, d.capacity(), sol::back32(Vec::new()), sol::n32(&vec![1, 2]), sol::n32(&Vec::new()), sol::n32(&spare(5, &[3])));
    let f = sol::evens(&spare(9, &[1i64, 4, 6, 7]));
    println!("{:?} {:?} {:?}", f, sol::evens(&vec![1, 3]), sol::evens(&Vec::new()));
    println!("{} {} {}", sol::drop_sum(spare(6, &[3i64, 4])), sol::drop_sum(Vec::new()), sol::drop_on(spare(3, &[true, true])));
    let g = sol::back64(spare(4, &[u64::MAX, 1]));
    println!("{} {} {:?} {} {:?}", sol::top64(&vec![2, u64::MAX]), sol::top64(&Vec::new()), g, g.capacity(), sol::back64(Vec::new()));
    let h = sol::add_u32(spare(3, &[u32::MAX]), 8);
    println!("{} {} {:?} {} {:?}", sol::n32u(&spare(4, &[1u32, 2])), sol::n32u(&Vec::new()), h, h.capacity(), sol::add_u32(Vec::new(), 0));
    println!("{:?} {:?}", sol::numbers(true), sol::numbers(false));
}
