use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
// LG7-7: copied from g19_rt_nested_record_entries.rs, plus a count of fresh allocations (ALLOCS).
// Every block the driver, the bindings and the runtime (Rust allocator) allocate, with its layout: live blocks must
// return to the start, and every dealloc / realloc must name the size and alignment the block was allocated with.
struct Checking;
static LIVE: AtomicI64 = AtomicI64::new(0);
static ALLOCS: AtomicI64 = AtomicI64::new(0);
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
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { LIVE.fetch_add(1, Ordering::Relaxed); ALLOCS.fetch_add(1, Ordering::Relaxed); let p = unsafe { System.alloc(l) }; rec(p, l); p }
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
    println!("start"); // the stdout buffer is allocated before the live count
    let live = LIVE.load(Ordering::Relaxed);
    run();
    println!("live {} bad {}", LIVE.load(Ordering::Relaxed) - live, BAD.load(Ordering::Relaxed));
}
// The fresh allocations of the three calls: the same on both back ends, so the rs/llvm binding adopts every
// row and String in place (no per-row or per-String copy) and matches the rs/rust output (hand Rust shape).
fn calls() -> (Vec<Vec<String>>, Vec<Vec<i64>>, Vec<Vec<bool>>) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let r = (sol::parse_csv(std::hint::black_box("a,b\n\"q,\"\"x\"\"\",가나\r\n\n,é,\nlast")),
        sol::grid(std::hint::black_box(6)), sol::flags(std::hint::black_box(4)));
    println!("allocs {}", ALLOCS.load(Ordering::Relaxed) - before);
    r
}
fn run() {
    let (rows, g, f): (Vec<Vec<String>>, Vec<Vec<i64>>, Vec<Vec<bool>>) = calls();
    assert_eq!(rows, vec![
        vec!["a".to_string(), "b".to_string()],
        vec!["q,\"x\"".to_string(), "가나".to_string()],
        vec!["".to_string(), "é".to_string(), "".to_string()],
        vec!["last".to_string()],
    ]);
    // the caller owns the rows: grow and move them like any Rust vector
    let mut owned = rows;
    owned[0].push("c".to_string());
    owned.push(Vec::new());
    println!("{} {} {}", owned.len(), owned[0].join("|"), owned[2].len());
    assert!(sol::parse_csv(std::hint::black_box("")).is_empty());

    assert_eq!(g.len(), 6);
    assert!(g[0].is_empty());
    for (k, row) in g.iter().enumerate() {
        assert_eq!(row.len(), k);
        for (j, v) in row.iter().enumerate() {
            assert_eq!(*v, (k * 100 + j) as i64);
        }
    }
    println!("{}", g.iter().map(|r| r.iter().sum::<i64>()).sum::<i64>());
    assert!(sol::grid(std::hint::black_box(0)).is_empty());

    assert_eq!(f, vec![vec![true], vec![true, false], vec![true, false, true], vec![true, false, true, false]]);
    println!("{}", f.iter().flatten().filter(|b| **b).count());

    // LG7-8 (R-6f-12b): the rows passed back in as hand Rust `&Vec<Vec<T>>`; up to 32 rows the rs/llvm row views
    // live on the stack (no allocation, as the rs/rust borrow). The first call probes the String word order once per
    // process (rs/llvm pruv__string_order, one small String), so it runs before the count.
    assert_eq!(sol::cell_bytes(&Vec::new()), 0);
    let before = ALLOCS.load(Ordering::Relaxed);
    let got = (sol::cell_bytes(&owned), sol::widest(&owned), sol::head_len(&owned), sol::grid_sum(&g), sol::true_count(&f));
    println!("params {} {} {} {} {} allocs {}", got.0, got.1, got.2, got.3, got.4, ALLOCS.load(Ordering::Relaxed) - before);
    // more than 32 rows (rs/llvm: one heap block of row views, freed after the call), and empty outer vectors
    let big: Vec<Vec<String>> = (0..40).map(|k| vec![k.to_string(), String::new()]).collect();
    println!("big {} {} {}", sol::cell_bytes(&big), sol::widest(&big), sol::head_len(&big));
    println!("empty {} {} {}", sol::cell_bytes(&Vec::new()), sol::grid_sum(&Vec::new()), sol::true_count(&vec![Vec::new()]));
}
