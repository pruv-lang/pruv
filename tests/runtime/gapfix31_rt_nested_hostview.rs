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

fn t(source: &str, n: i64) -> sol::Thread {
    sol::Thread { source: source.to_string(), n }
}
fn main() {
    let rows = vec![
        sol::Row { id: "a".to_string(), threads: sol::Threads::Listed(vec![t("s1", 3), t("é모델", 40), t("", -5)]),
                   opt: Some(vec![t("x", 0), t("yy", 0)]), plain: vec![t("p", 2)] },
        sol::Row { id: "".to_string(), threads: sol::Threads::Absent, opt: None, plain: vec![] },
        sol::Row { id: "c".to_string(), threads: sol::Threads::Other("기타".to_string()), opt: Some(vec![]), plain: vec![t("q", 1), t("r", 5000)] },
        sol::Row { id: "d".to_string(), threads: sol::Threads::Listed(vec![]), opt: None, plain: vec![t("", 9)] },
    ];
    let empty: Vec<sol::Row> = Vec::new();
    // the first calls (a once-per-process String layout probe may allocate)
    println!("{} {} {} {}", sol::listed_total(&rows), sol::opt_plain(&rows), sol::via_callee(&rows), sol::passed_whole(&rows));
    println!("{} {} {} {}", sol::listed_total(&empty), sol::opt_plain(&empty), sol::via_callee(&empty), sol::passed_whole(&empty));
    // read-only calls after the first: no allocation in the binding or the body
    let before = ALLOCS.load(Ordering::Relaxed);
    let mut acc = 0i64;
    for _ in 0..100 {
        acc += sol::listed_total(&rows);
        acc += sol::opt_plain(&rows);
        acc += sol::via_callee(&rows);
        acc += sol::passed_whole(&rows);
    }
    let after = ALLOCS.load(Ordering::Relaxed);
    println!("acc {} allocs {}", acc, after - before);
}
