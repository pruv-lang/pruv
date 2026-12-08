
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct CountingAllocator;
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn record_alloc(size: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    let current = CURRENT.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(current, Relaxed);
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { record_alloc(layout.size()); }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc_zeroed(layout);
        if !ptr.is_null() { record_alloc(layout.size()); }
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let next = System.realloc(ptr, layout, size);
        if !next.is_null() {
            CURRENT.fetch_sub(layout.size(), Relaxed);
            record_alloc(size);
        }
        next
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        CURRENT.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn num(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.num() != 0 }
}

type Columns = [Vec<i64>; 4];

fn peak_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("VmHWM:"))
            .and_then(|l| l.split_whitespace().next()?.parse().ok()))
        .unwrap_or(0)
}

macro_rules! lane {
    ($module:ident, $case:ident, $bench:ident) => {
        fn $case(line: &str) -> String {
            let mut input = Input(line.split_whitespace());
            let output = match input.word() {
                "requested_cookies" => ($module::requested_cookies(input.flag(), input.flag()) as i64).to_string(),
                "login_code" => ($module::login_code(input.flag(), input.flag(), input.flag(), input.flag()) as i64).to_string(),
                "skip_add" => ($module::skip_add(input.num(), input.num()) as i64).to_string(),
                "add_skip" => {
                    let (reason, delta) = (input.num() as usize, input.num());
                    let mut counts: [i64; 6] = std::array::from_fn(|_| input.num());
                    $module::add_skip(&mut counts, reason, delta);
                    counts.map(|count| count.to_string()).join(" ")
                }
                "progress_delay" => ($module::progress_delay(input.num(), input.num()) as i64).to_string(),
                "progress_due" => ($module::progress_due(input.num(), input.num()) as i64).to_string(),
                "cookie_batch" => ($module::cookie_batch(input.num()) as i64).to_string(),
                "sources_timeout_ms" => ($module::sources_timeout_ms() as i64).to_string(),
                "part_failed" => ($module::part_failed(input.flag(), input.flag(), input.flag(), input.flag(), input.flag()) as i64).to_string(),
                "save_passwords" => ($module::save_passwords(input.flag(), input.flag(), input.flag(), input.flag()) as i64).to_string(),
                "final_status" => ($module::final_status(input.flag(), input.flag(), input.flag()) as i64).to_string(),
                "start_code" => ($module::start_code(input.flag(), input.flag()) as i64).to_string(),
                "save_error_code" => ($module::save_error_code(input.flag(), input.flag(), input.flag()) as i64).to_string(),
                op @ ("blank_result" | "failed_result") => {
                    let (browser, passwords, cookies) = (input.flag(), input.flag(), input.flag());
                    let r = if op == "blank_result" {
                        $module::blank_result(browser, passwords, cookies)
                    } else {
                        $module::failed_result(browser, passwords, cookies, input.num())
                    };
                    format!("{} {} {} {} {} {} {} {} {} {}", r.status, r.error,
                        r.passwords_requested as i64, r.cookies_requested as i64,
                        r.passwords_read, r.passwords_added, r.passwords_updated, r.passwords_kept,
                        r.cookies_read, r.cookies_added)
                }
                "login_batch" => {
                    let count = input.num() as usize;
                    let mut columns: Columns = std::array::from_fn(|_| Vec::with_capacity(count));
                    for _ in 0..count {
                        for column in &mut columns { column.push(input.num()); }
                    }
                    let [password, origin, otp, valid] = &columns;
                    let r = $module::login_batch(password, origin, otp, valid);
                    let mut text = format!("{} {} {}", r.no_password, r.unsupported_origin, r.bad_otp);
                    for code in r.codes.as_slice() { write!(text, " {code}").unwrap(); }
                    text
                }
                op => panic!("unknown entry {op}"),
            };
            assert!(input.0.next().is_none());
            output
        }

        fn $bench(cell: &str) {
            let columns: Columns = if cell == "login_code-M" {
                let mut seed = 0x8ca6a3ff_u32;
                let mut columns = std::array::from_fn(|_| Vec::with_capacity(100_000));
                for _ in 0..100_000 {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    columns[0].push((seed >> 28 != 0) as i64);
                    columns[1].push(((seed >> 24) & 3 != 0) as i64);
                    columns[2].push(((seed >> 20) & 1 != 0) as i64);
                    columns[3].push(((seed >> 16) & 3 != 0) as i64);
                }
                columns
            } else {
                std::array::from_fn(|_| Vec::new())
            };
            let calls = if cell == "login_code-M" { 32 } else { 2_000_000 };
            let baseline = CURRENT.load(Relaxed);
            PEAK.store(baseline, Relaxed);
            ALLOCS.store(0, Relaxed);
            let start = Instant::now();
            match cell {
                "login_code-M" => {
                    let [p, o, t, v] = black_box(&columns);
                    for _ in 0..calls {
                        black_box($module::login_batch(p, o, t, v));
                    }
                }
                "skip_add-tiny" => {
                    for i in 0..calls {
                        let (count, delta) = black_box((i, (i & 15) - 7));
                        black_box($module::skip_add(count, delta));
                    }
                }
                "progress_due-tiny" => {
                    for i in 0..calls {
                        let (now, last) = black_box((1000 + (i & 511), 1000));
                        black_box($module::progress_due(now, last));
                    }
                }
                _ => panic!("unknown cell {cell}"),
            }
            let ns = start.elapsed().as_secs_f64() * 1e9 / calls as f64;
            let allocs = ALLOCS.load(Relaxed);
            let heap = PEAK.load(Relaxed) - baseline;
            println!("{ns:.5} {} {allocs} {heap}", peak_kib());
        }
    };
}

lane!(hand, hand_case, hand_bench);
lane!(sol, pruv_case, pruv_bench);

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [command, lane, cell] = args.as_slice() {
        assert_eq!(command, "bench");
        match lane.as_str() {
            "hand" => hand_bench(cell),
            "pruv" => pruv_bench(cell),
            _ => panic!("unknown lane {lane}"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", hand_case(&line), pruv_case(&line));
    }
}
