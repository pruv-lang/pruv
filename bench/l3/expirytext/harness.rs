#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

macro_rules! key {
    ($module:ident, $tag:expr) => {
        match $tag {
            0 => $module::ExpiryKey::Keep,
            1 => $module::ExpiryKey::Unset,
            2 => $module::ExpiryKey::Clear,
            3 => $module::ExpiryKey::Hour,
            4 => $module::ExpiryKey::Today,
            5 => $module::ExpiryKey::Tomorrow,
            6 => $module::ExpiryKey::Week,
            7 => $module::ExpiryKey::Custom,
            _ => unreachable!(),
        }
    };
}

fn decode(hex: &str) -> String {
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn check(line: &str) -> (String, String) {
    let mut parts = line.split('\t');
    macro_rules! take {
        () => { parts.next().unwrap() };
    }
    macro_rules! number {
        () => { take!().parse().unwrap() };
    }
    macro_rules! bit {
        () => { take!().parse::<u8>().unwrap() != 0 };
    }
    macro_rules! both {
        ($name:ident $(, $arg:expr)*) => {
            (format!("{:?}", hand::$name($($arg),*)), format!("{:?}", sol::$name($($arg),*)))
        };
    }
    let op = take!();
    let result = match op {
        "L" => (
            format!("{} {} {}", hand::MARGIN_MS, hand::MINUTE, hand::RESYNC_MS),
            format!("{} {} {}", sol::margin_ms(), sol::minute(), sol::resync_ms()),
        ),
        "E" => {
            let expired = bit!();
            (u8::from(hand::is_expired(expired)).to_string(),
             u8::from(sol::is_expired(expired)).to_string())
        }
        "F" | "T" => {
            let expired = bit!();
            let hex = take!();
            let at = (hex != "-").then(|| decode(hex));
            let port = if op == "T" {
                u8::from(sol::is_timed(expired, at.is_some())).to_string()
            } else {
                "-".into()
            };
            (u8::from(hand::is_timed(expired, at.as_deref())).to_string(), port)
        }
        "B" => {
            let (expired, at, now, day) = (bit!(), number!(), number!(), number!());
            let bucket = sol::left_bucket(expired, at, now, day);
            let port = match bucket {
                sol::LeftBucket::Minutes | sol::LeftBucket::Hours => {
                    format!("{bucket:?}({})", sol::left_count(at, now))
                }
                _ => format!("{bucket:?}"),
            };
            (format!("{:?}", hand::left_bucket(expired, at, now, day)), port)
        }
        "N" => {
            let (at, now, midnight) = (number!(), number!(), number!());
            both!(next_text_change, at, now, midnight)
        }
        "D" => {
            let (at, since) = (number!(), number!());
            both!(due, at, since)
        }
        "I" => {
            let (at, since, woke) = (number!(), number!(), number!());
            (u8::from(hand::is_due(at, since, woke)).to_string(),
             u8::from(sol::is_due(at, since, woke)).to_string())
        }
        "P" => {
            let (date, time) = (decode(take!()), decode(take!()));
            macro_rules! fields {
                ($value:expr) => {
                    $value.map(|f| format!("{} {} {} {} {}", f.year, f.month, f.day, f.hour, f.minute))
                        .unwrap_or_else(|| "Invalid".into())
                };
            }
            #[cfg(pruv_llvm)]
            let port = "-".into();
            #[cfg(not(pruv_llvm))]
            let port = fields!(sol::parse_custom(&date, &time));
            (fields!(hand::parse_custom(&date, &time)), port)
        }
        "R" => {
            let tag: u8 = number!();
            let picked = take!().parse::<i64>().ok();
            let (now, today, tomorrow, custom_at, custom_ok) = (number!(), number!(), number!(), number!(), bit!());
            (
                format!("{:?}", hand::resolve_expiry(key!(hand, tag), picked, now, today, tomorrow, custom_at, custom_ok)),
                format!("{:?}", sol::resolve_expiry(key!(sol, tag), picked, now, today, tomorrow, custom_at, custom_ok)),
            )
        }
        op => panic!("unknown case {op}"),
    };
    assert!(parts.next().is_none());
    result
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(pointer, layout, size)
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        System.dealloc(pointer, layout);
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn measure(rounds: usize, repetitions: usize, mut call: impl FnMut(usize) -> u64) {
    let mut times = Vec::with_capacity(rounds);
    let mut allocs = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
    for _ in 0..rounds {
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for index in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(call(black_box(index))));
        }
        times.push(start.elapsed().as_nanos());
        allocs.push(ALLOCS.load(Relaxed));
    }
    times.sort_unstable();
    allocs.sort_unstable();
    println!("{} {} {}", times[rounds / 2], allocs[rounds / 2], checksum);
}

macro_rules! hand_bucket_code {
    ($bucket:expr) => {
        match $bucket {
            hand::LeftBucket::Ended => 0,
            hand::LeftBucket::Minutes(n) => n as u64,
            hand::LeftBucket::Hours(n) => 60 + n as u64,
            hand::LeftBucket::Today => 63,
            hand::LeftBucket::Tomorrow => 64,
            hand::LeftBucket::Date => 65,
        }
    };
}

macro_rules! resolved_code {
    ($m:ident, $resolved:expr) => {
        match $resolved {
            $m::Resolved::Keep => 0,
            $m::Resolved::Clear => 1,
            $m::Resolved::Invalid => 2,
            $m::Resolved::At(ms) => ms as u64,
        }
    };
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    const M: usize = 1_000_000;
    const NOW: i64 = 1_709_251_200_000;
    macro_rules! lane {
        ($m:ident) => {
            match cell {
                "next_text_change" => measure(rounds, M, |i| {
                    let at = NOW + (i % 1_600) as i64 * 60_000 + 1;
                    $m::next_text_change(at, NOW, NOW + 86_400_000) as u64
                }),
                "is_due" => measure(rounds, 2 * M, |i| {
                    let since = NOW;
                    let at = since + (i % 5) as i64 - 2;
                    let woke = since + (i % 30_002) as i64 - 1;
                    u64::from($m::is_due(at, since, woke))
                }),
                "resolve_expiry" => measure(rounds, M, |i| {
                    let key = key!($m, i % 8);
                    let picked = (i & 8 != 0).then_some(NOW + 1);
                    resolved_code!($m, $m::resolve_expiry(
                        key, picked, NOW, NOW + 86_340_000, NOW + 172_740_000,
                        NOW + 86_400_000, i & 16 != 0,
                    ))
                }),
                _ => panic!("unknown smoke cell {cell}"),
            }
        };
    }
    if cell == "left_bucket" {
        let inputs = |i: usize| (i % 67 == 0, NOW + (i % 300) as i64 * 60_000);
        return match lane {
            "hand" => measure(rounds, M, |i| {
                let (expired, at) = inputs(i);
                hand_bucket_code!(hand::left_bucket(expired, at, NOW, 0))
            }),
            "pruv" => measure(rounds, M, |i| {
                let (expired, at) = inputs(i);
                match sol::left_bucket(expired, at, NOW, 0) {
                    sol::LeftBucket::Ended => 0,
                    sol::LeftBucket::Minutes => sol::left_count(at, NOW) as u64,
                    sol::LeftBucket::Hours => 60 + sol::left_count(at, NOW) as u64,
                    sol::LeftBucket::Today => 63,
                    sol::LeftBucket::Tomorrow => 64,
                    sol::LeftBucket::Date => 65,
                }
            }),
            _ => panic!("unknown lane {lane}"),
        };
    }
    match lane {
        "hand" => lane!(hand),
        "pruv" => lane!(sol),
        _ => panic!("unknown lane {lane}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let (hand, pruv) = check(&line.unwrap());
                println!("{hand}\t{pruv}");
            }
        }
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
