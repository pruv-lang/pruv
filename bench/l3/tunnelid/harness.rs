#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
// Row protocol: text is hex (`~` is empty), `-` is None; the IP version is `-` / `4` / `6`.
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(layout.size() as u64, Ordering::Relaxed) + layout.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(token: &str) -> String {
    if token == "~" { return String::new(); }
    let bytes = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

trait Bytes { fn u8s(&self) -> &[u8]; }
impl Bytes for String { fn u8s(&self) -> &[u8] { self.as_bytes() } }
#[cfg(llvm)]
impl Bytes for sol::pruv_owned::PruvText { fn u8s(&self) -> &[u8] { self.as_slice() } }

fn hex(value: &[u8]) -> String {
    if value.is_empty() { return "~".into(); }
    value.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn option<T: Bytes>(value: Option<T>) -> String {
    match value {
        Some(text) => hex(text.u8s()),
        None => "-".into(),
    }
}

fn size<T: Bytes>(value: &Option<T>) -> usize {
    match value {
        Some(text) => text.u8s().len() + 1,
        None => 0,
    }
}

// getrusage(RUSAGE_SELF): ru_maxrss is bytes on macOS and KiB on Linux.
#[repr(C)]
struct Usage { times: [i64; 4], maxrss: i64, rest: [i64; 13] }
extern "C" { fn getrusage(who: i32, usage: *mut Usage) -> i32; }

fn max_rss_bytes() -> i64 {
    let mut usage = Usage { times: [0; 4], maxrss: 0, rest: [0; 13] };
    assert_eq!(unsafe { getrusage(0, &mut usage) }, 0);
    if cfg!(target_os = "macos") { usage.maxrss } else { usage.maxrss * 1024 }
}

macro_rules! cases {
    ($lane:ident, $line:expr) => {{
        let fields: Vec<_> = $line.split_whitespace().collect();
        let flag = || fields[1] == "1";
        let count = || fields[2].parse::<usize>().unwrap();
        match fields[0] {
            "P" => match $lane::ip_version(&decode(fields[1])) {
                Some($lane::IpVersion::V4) => "4".to_string(),
                Some($lane::IpVersion::V6) => "6".to_string(),
                None => "-".to_string(),
            },
            "I" => {
                let login = if fields[1] == "-" { None } else { Some(decode(fields[1])) };
                option($lane::ts_identity(&login))
            }
            "T" => option($lane::ts_login(flag(), count(), &decode(fields[3]))),
            "C" => option($lane::cf_source(flag(), count(), &decode(fields[3]))),
            _ => panic!("unknown case"),
        }
    }};
}

fn measure(name: &str, lane: &str, rounds: usize, calls: usize, mut batch: impl FnMut() -> usize) {
    black_box(batch());
    let mut times = Vec::with_capacity(rounds);
    let mut check = 0;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let start_allocs = ALLOCS.load(Ordering::Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        check = black_box(batch());
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Ordering::Relaxed) - start_allocs;
    let peak = PEAK.load(Ordering::Relaxed) - base;
    let rss = max_rss_bytes();
    times.sort_unstable();
    let median = times[rounds / 2];
    let per_call = median as f64 / calls as f64;
    let allocs_per_round = allocs as f64 / rounds as f64;
    println!(
        "{{\"name\":\"{name}\",\"lane\":\"{lane}\",\"calls\":{calls},\"median_ns\":{median},\"per_call_ns\":{per_call},\"allocs_per_round\":{allocs_per_round},\"peak\":{peak},\"max_rss\":{rss},\"check\":{check}}}"
    );
}

// One lane per process, so max RSS belongs to that lane.
macro_rules! measure_lane {
    ($which:expr, $name:expr, $rounds:expr, $calls:expr, |$lane:ident| $batch:expr) => {
        if $which == "hand" {
            measure($name, "hand", $rounds, $calls, { use crate::hand as $lane; $batch });
        } else {
            measure($name, "pruv", $rounds, $calls, { use crate::sol as $lane; $batch });
        }
    };
}

fn perf(rounds: usize, cell: &str, which: &str) {
    match cell {
        "is_ip" => {
            let inputs: Vec<_> = (0..100_000)
                .map(|i| match i % 3 {
                    0 => format!("10.{}.{}.{}", i >> 16, (i >> 8) & 255, i & 255),
                    1 => format!("2001:DB8::{:x}:{:x}%en0", i >> 16, i & 65535),
                    _ => format!("2001:g{i:x}::junk"),
                })
                .collect();
            measure_lane!(which, "M ip_version", rounds, inputs.len(), |lane| || {
                inputs.iter().map(|value| match lane::ip_version(black_box(value)) {
                    Some(lane::IpVersion::V4) => 4,
                    Some(lane::IpVersion::V6) => 6,
                    None => 0,
                }).sum()
            });
        }
        "cf_tiny" => {
            let calls = 4096;
            measure_lane!(which, "M cf_source_tiny", rounds, calls, |lane| || {
                (0..calls).map(|i| {
                    let value = if i % 2 == 0 { " ::ABCD " } else { " 01.0.0.1 " };
                    size(&black_box(lane::cf_source(true, 1, black_box(value))))
                }).sum()
            });
        }
        "identity_tiny" => {
            let calls = 4096;
            let logins = [Some("alice@example.com".to_string()), None];
            measure_lane!(which, "M ts_identity_tiny", rounds, calls, |lane| || {
                (0..calls).map(|i| size(&black_box(lane::ts_identity(black_box(&logins[i % 2]))))).sum()
            });
        }
        "login_long" => {
            let login = format!(" \t{}\r ", "aBc-XYZ0-é".repeat(10_000));
            let calls = 32;
            measure_lane!(which, "L ts_login_long", rounds, calls, |lane| || {
                (0..calls).map(|_| size(&black_box(lane::ts_login(false, 1, black_box(&login))))).sum()
            });
        }
        "cf_long" => {
            let junk = "2001:DB8::1g".repeat(8_334);
            let calls = 32;
            measure_lane!(which, "L cf_source_long_junk", rounds, calls, |lane| || {
                (0..calls).map(|_| size(&black_box(lane::cf_source(true, 1, black_box(&junk))))).sum()
            });
        }
        _ => panic!("unknown cell"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                println!("{}\t{}", cases!(hand, line), cases!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], &args[4]),
        _ => panic!("usage: cases FILE | perf ROUNDS CELL LANE"),
    }
}
