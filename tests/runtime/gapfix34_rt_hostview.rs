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

fn ans(k: &str, v: usize) -> sol::Answer { sol::Answer { key: k.to_string(), value: v } }
fn main() {
    let some = Some(vec![ans("ab", 10), ans("é", 5), ans("", 2000), ans("xyz", 1)]);
    let none: Option<Vec<sol::Answer>> = None;
    let empty = Some(Vec::new());
    use sol::State::*;
    let lists = vec![
        sol::List { name: "a".to_string(), states: Some(vec![Idle, Busy(4), Done, Busy(-3)]), flags: vec![sol::Flag::On, sol::Flag::Off, sol::Flag::On] },
        sol::List { name: "".to_string(), states: None, flags: vec![] },
        sol::List { name: "c".to_string(), states: Some(vec![]), flags: vec![sol::Flag::Off] },
    ];
    let no_lists: Vec<sol::List> = Vec::new();
    let ss = vec![Busy(3), Idle, Done, Busy(2000)];
    let fs = vec![sol::Flag::On, sol::Flag::On, sol::Flag::Off];
    println!("{} {}", sol::state_mix(&ss, &fs), sol::state_mix(&Vec::new(), &Vec::new()));
    // the first calls (a once-per-process String layout probe may allocate)
    println!("{} {} {} {} {}", sol::answers_total(&some), sol::answers_total(&none), sol::answers_total(&empty), sol::busy_total(&lists), sol::busy_total(&no_lists));
    // read-only calls after the first: no allocation in the binding or the body
    let busy = vec![sol::List { name: String::new(), states: Some(vec![Busy(9)]), flags: vec![] }];
    let absent = vec![sol::List { name: String::new(), states: None, flags: vec![] }];
    assert!(!sol::first_busy(&absent));
    let before = ALLOCS.load(Ordering::Relaxed);
    let mut acc = 0i64;
    for _ in 0..100 {
        acc += sol::answers_total(&some) as i64 + sol::answers_total(&none) as i64;
        assert!(sol::first_busy(&busy));
        assert!(!sol::first_busy(&lists));
        acc += sol::busy_total(&lists) + sol::state_mix(&ss, &fs);
    }
    let after = ALLOCS.load(Ordering::Relaxed);
    println!("acc {} allocs {}", acc, after - before);
}
