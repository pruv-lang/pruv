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
fn run() {
    let b = sol::make_b("abc", 3, true);
    let none = sol::make_b("q", 3, false);
    println!("{} {:?} {:?} {}", b.id, b.a.labels, b.n, sol::score_b(&b));
    println!("{:?} {}", none.n, sol::score_b(&none));
    let mine = sol::B { id: "hello".to_string(), a: sol::A { labels: vec!["l1".to_string(), "two".to_string(), "x".to_string()] }, n: Some(7) };
    println!("{} {}", sol::score_b(&mine), sol::take_b(mine));
    println!("{}", sol::take_b(b));
    let b2 = sol::make_b2("zz", 5);
    println!("{:?} {:?} {}", b2.a.n, b2.a.labels, sol::score_b2(&b2));
    let my2 = sol::B2 { id: "i".to_string(), a: sol::A2 { n: None, labels: vec![] } };
    println!("{}", sol::score_b2(&my2));
    let c = sol::make_c("key");
    println!("{:?} {} {:?} {}", c.a.labels, c.rows[0].key, c.n, sol::score_c(&c));
    let myc = sol::C { a: sol::A { labels: vec!["m".to_string()] }, rows: vec![sol::W { key: "a".to_string() }, sol::W { key: "bb".to_string() }], n: Some(2) };
    println!("{}", sol::score_c(&myc));
}
