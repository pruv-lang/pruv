#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn input(wire: &str) -> f64 {
    match wire {
        "+zero" => 0.0,
        "-zero" => -0.0,
        "nan" => f64::NAN,
        "+inf" => f64::INFINITY,
        "-inf" => f64::NEG_INFINITY,
        bits => f64::from_bits(u64::from_str_radix(bits, 16).unwrap()),
    }
}

fn kind(tag: u8) -> &'static str {
    match tag {
        0 => "dns",
        1 => "offline",
        2 => "refused",
        3 => "cert",
        4 => "timeout",
        5 => "generic",
        _ => panic!("invalid load error tag"),
    }
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let code = input(&line.unwrap());
        println!(
            "{}\t{}",
            kind(hand::load_error_kind(code)),
            kind(sol::load_error_kind(code)),
        );
    }
}

fn sample(call: fn(f64) -> u8, passes: usize) {
    let codes: Vec<_> = io::stdin().lock().lines().map(|line| input(&line.unwrap())).collect();
    let call = black_box(call);
    let before = memory::snapshot();
    let now = Instant::now();
    for _ in 0..passes {
        for &code in &codes {
            black_box(call(black_box(code)));
        }
    }
    memory::report(now, before);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        None => cases(),
        Some("hand") => sample(hand::load_error_kind, args[2].parse().unwrap()),
        Some("port") => sample(sol::load_error_kind, args[2].parse().unwrap()),
        _ => panic!("invalid benchmark lane"),
    }
}

// Count allocator calls and additional peak live bytes in the timed region.
mod memory {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::time::Instant;

    struct Counting;
    static ALLOCS: AtomicU64 = AtomicU64::new(0);
    static LIVE: AtomicU64 = AtomicU64::new(0);
    static PEAK: AtomicU64 = AtomicU64::new(0);

    fn grow(bytes: usize) {
        ALLOCS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(bytes as u64, Relaxed) + bytes as u64;
        PEAK.fetch_max(live, Relaxed);
    }

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let result = System.alloc(layout);
            if !result.is_null() {
                grow(layout.size());
            }
            result
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            LIVE.fetch_sub(layout.size() as u64, Relaxed);
            System.dealloc(ptr, layout);
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let result = System.realloc(ptr, layout, size);
            if !result.is_null() {
                LIVE.fetch_sub(layout.size() as u64, Relaxed);
                grow(size);
            }
            result
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    pub fn snapshot() -> (u64, u64) {
        let live = LIVE.load(Relaxed);
        PEAK.store(live, Relaxed);
        (ALLOCS.load(Relaxed), live)
    }

    pub fn report(start: Instant, (allocations, live): (u64, u64)) {
        println!(
            "{} {} {}",
            start.elapsed().as_nanos(),
            ALLOCS.load(Relaxed) - allocations,
            PEAK.load(Relaxed) - live,
        );
    }
}
