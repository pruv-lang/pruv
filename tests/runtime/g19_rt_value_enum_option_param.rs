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
fn code(e: &sol::ExitCode) -> String { match e { sol::ExitCode::Code(n) => format!("code{}", n), sol::ExitCode::Absent => "absent".to_string() } }
fn run() {
    let d = sol::make_d("abc", "note", 3, true);
    let e = sol::make_d("x", "", -1, false);
    println!("{} {:?} {} {}", d.id, d.s, code(&d.e), d.k);
    println!("{:?} {}", e.s, code(&e.e));
    println!("{} {}", sol::score_d(&d), sol::score_d(&e));
    let mine = sol::D { id: "hello".to_string(), s: Some("abcdef".to_string()), e: sol::ExitCode::Code(9), m: sol::Mode::Run, k: 11 };
    println!("{} {}", sol::score_d(&mine), sol::take_d(mine));
    println!("{} {}", sol::take_d(d), sol::take_d(e));
}
