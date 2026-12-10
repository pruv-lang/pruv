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

fn row(id: &str, speeds: &[&str], kind: sol::Kind, note: Option<&str>) -> sol::Row {
    sol::Row { id: id.to_string(), speeds: speeds.iter().map(|s| s.to_string()).collect(), kind, note: note.map(str::to_string) }
}
fn main() {
    let rows = vec![
        row("a", &["fast", "slow"], sol::Kind::Read, None),
        row("é모델", &["빠름", "priority", ""], sol::Kind::Other("기타x".to_string()), Some("노트")),
        row("c", &[], sol::Kind::Read, Some("n")),
    ];
    let same = vec![row("x", &["s"], sol::Kind::Search, None), row("y", &[], sol::Kind::Search, Some(""))];
    let empty: Vec<sol::Row> = Vec::new();
    // the first calls (a once-per-process String layout probe may allocate)
    println!("{:?} {:?} {:?} {:?}", sol::find_speed(&rows, "a", "slow"), sol::find_speed(&rows, "é모델", "priority"),
             sol::find_speed(&rows, "é모델", "none"), sol::find_speed(&empty, "a", "fast"));
    println!("{:?} {:?} {:?}", sol::find_speed(&rows, "c", "x"), sol::find_speed(&rows, "zz", "fast"), sol::find_speed(&rows, "é모델", ""));
    println!("{} {} {} {}", sol::all_same(&rows), sol::all_same(&same), sol::all_same(&empty), sol::all_same(&rows[..1].iter().map(|r| row(&r.id, &[], sol::Kind::Read, None)).collect()));
    println!("{} {} {}", sol::text_bytes(&rows), sol::text_bytes(&same), sol::text_bytes(&empty));
    let dup = vec![row("é모델", &[], sol::Kind::Read, None), row("é모델", &["x"], sol::Kind::Search, Some("n"))];
    println!("{} {} {} {}", sol::count_first(&rows), sol::count_first(&same), sol::count_first(&empty), sol::count_first(&dup));
    // read-only calls after the first: no allocation in the binding or the body
    let before = ALLOCS.load(Ordering::Relaxed);
    let mut acc = 0usize;
    for _ in 0..100 {
        acc += sol::find_speed(&rows, "é모델", "priority").unwrap_or(9);
        acc += sol::all_same(&same) as usize;
        acc += sol::text_bytes(&rows);
        acc += sol::count_first(&dup);
    }
    let after = ALLOCS.load(Ordering::Relaxed);
    println!("acc {} allocs {}", acc, after - before);
}
