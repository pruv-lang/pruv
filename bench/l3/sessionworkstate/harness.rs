#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod port;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ENABLED: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn added(bytes: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if ENABLED.load(Relaxed) && !ptr.is_null() {
            added(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc_zeroed(layout);
        if ENABLED.load(Relaxed) && !ptr.is_null() {
            added(layout.size());
        }
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let replacement = System.realloc(ptr, layout, new_size);
        if ENABLED.load(Relaxed) && !replacement.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            added(new_size);
        }
        replacement
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ENABLED.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Input {
    status: String,
    has_compacting: bool,
    compacting: bool,
    has_delegating: bool,
    delegating: f64,
}

fn read_input(line: &str) -> Input {
    let fields: Vec<_> = line.split('\t').collect();
    let [status, has_compacting, compacting, has_delegating, delegating] = fields[..] else {
        panic!("invalid session work state");
    };
    let bytes = (0..status.len()).step_by(2)
        .map(|at| u8::from_str_radix(&status[at..at + 2], 16).unwrap())
        .collect();
    Input {
        status: String::from_utf8(bytes).unwrap(),
        has_compacting: has_compacting == "1",
        compacting: compacting == "1",
        has_delegating: has_delegating == "1",
        delegating: f64::from_bits(u64::from_str_radix(delegating, 16).unwrap()),
    }
}

macro_rules! calls {
    ($module:ident, $busy:ident, $working:ident, $row:ident) => {
        fn $busy(input: &Input) -> bool {
            $module::is_busy(&input.status, input.has_compacting, input.compacting)
        }
        fn $working(input: &Input) -> bool {
            $module::is_working(&input.status, input.has_compacting, input.compacting,
                input.has_delegating, input.delegating)
        }
        fn $row(input: &Input) -> bool {
            $module::is_row_working(&input.status, input.has_compacting, input.compacting,
                input.has_delegating, input.delegating)
        }
    };
}
calls!(hand, hand_busy, hand_working, hand_row_working);
calls!(port, port_busy, port_working, port_row_working);

fn compare(
    cases: &[Input],
    busy: fn(&Input) -> bool,
    working: fn(&Input) -> bool,
    row: fn(&Input) -> bool,
) {
    for input in cases {
        println!("{} {} {}", u8::from(busy(input)), u8::from(working(input)), u8::from(row(input)));
    }
}

fn measure(cases: &[Input], call: impl Fn(&Input) -> bool) {
    let repetitions = 12_000_000 / cases.len();
    ENABLED.store(true, Relaxed);
    let start = Instant::now();
    for _ in 0..repetitions {
        for input in cases {
            black_box(call(black_box(input)));
        }
    }
    let elapsed = start.elapsed();
    ENABLED.store(false, Relaxed);
    let count = cases.len() * repetitions;
    assert_eq!(LIVE.load(Relaxed), 0);
    println!("{} {} {}", elapsed.as_nanos() as f64 / count as f64,
             ALLOCS.load(Relaxed), PEAK.load(Relaxed));
}

fn main() {
    let cases: Vec<Input> = io::stdin().lock().lines()
        .map(|line| read_input(&line.unwrap())).collect();
    match std::env::args().nth(1).as_deref() {
        Some("hand") => compare(&cases, hand_busy, hand_working, hand_row_working),
        Some("port") => compare(&cases, port_busy, port_working, port_row_working),
        Some("time-hand-busy") => measure(&cases, hand_busy),
        Some("time-port-busy") => measure(&cases, port_busy),
        Some("time-hand-working") => measure(&cases, hand_working),
        Some("time-port-working") => measure(&cases, port_working),
        Some("time-hand-row-working") => measure(&cases, hand_row_working),
        Some("time-port-row-working") => measure(&cases, port_row_working),
        _ => panic!("expected a lane and, for timing, a predicate"),
    }
}
