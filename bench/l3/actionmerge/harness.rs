#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
        PEAK.fetch_max(live, Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

#[repr(C)]
struct Usage { times: [i64; 4], maxrss: i64, rest: [i64; 13] }
extern "C" { fn getrusage(who: i32, usage: *mut Usage) -> i32; }

fn max_rss_bytes() -> i64 {
    let mut usage = Usage { times: [0; 4], maxrss: 0, rest: [0; 13] };
    assert_eq!(unsafe { getrusage(0, &mut usage) }, 0);
    if cfg!(target_os = "macos") { usage.maxrss } else { usage.maxrss * 1024 }
}

fn decode(word: &str) -> String {
    if word == "_" {
        return String::new();
    }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn int(word: &str) -> Option<i64> {
    if word == "-" { None } else { Some(word.parse().unwrap()) }
}

const FIELD_NAMES: [&str; 7] = ["idleSeconds", "retryMax", "retryDelaySeconds", "aiDailyMax",
    "chain.maxDepth", "chain.maxPerRoot", "chain.maxPerHour"];

// One set of host conversions per lane: the two modules declare the same types.
macro_rules! host {
    ($host:ident, $lane:ident) => {
        mod $host {
            use super::$lane as port;
            use super::{decode, int, FIELD_NAMES};

            fn text(check: port::Check) -> String {
                match check {
                    port::Check::Ok => "ok".to_string(),
                    port::Check::CommandLength => format!("command_length:{}", port::command_max()),
                    port::Check::CommandOneLine => "command_one_line".to_string(),
                    port::Check::Range(field) => {
                        let name = FIELD_NAMES[match field {
                            port::Field::Idle => 0,
                            port::Field::RetryMax => 1,
                            port::Field::RetryDelay => 2,
                            port::Field::AiDaily => 3,
                            port::Field::MaxDepth => 4,
                            port::Field::MaxPerRoot => 5,
                            port::Field::MaxPerHour => 6,
                        }];
                        format!("range:{name}:{}:{}", port::field_min(field), port::field_max(field))
                    }
                    port::Check::DeliverSession => format!("deliver_session:{}", port::session_max()),
                    port::Check::DeliverPrefix => format!("deliver_prefix:{}", port::value_max()),
                }
            }

            fn numbers(words: &[&str]) -> port::Numbers {
                port::Numbers { idle: int(words[0]), retry: int(words[1]), delay: int(words[2]), daily: int(words[3]) }
            }

            fn deliver(word: &str) -> port::Deliver {
                match word {
                    "0" => port::Deliver::Absent,
                    "1" => port::Deliver::Given(port::Prefix::Absent),
                    "2" => port::Deliver::Given(port::Prefix::NotText),
                    "3" => port::Deliver::Given(port::Prefix::Text),
                    _ => panic!("deliver {word}"),
                }
            }

            fn chain(word: &str) -> Option<port::Chain> {
                if word == "-" {
                    return None;
                }
                let parts: Vec<_> = word.split(',').collect();
                Some(port::Chain { depth: int(parts[0]), root: int(parts[1]), hour: int(parts[2]) })
            }

            pub fn case(op: &str, args: &[&str]) -> String {
                let n = |i: usize| args[i].parse::<i64>().unwrap();
                let s = |i: usize| decode(args[i]);
                match op {
                    "K" => {
                        let i = n(0) as usize;
                        let fields = [port::Field::Idle, port::Field::RetryMax, port::Field::RetryDelay,
                            port::Field::AiDaily, port::Field::MaxDepth, port::Field::MaxPerRoot,
                            port::Field::MaxPerHour];
                        match i {
                            0 => port::command_max().to_string(),
                            1 => port::session_max().to_string(),
                            2 => port::value_max().to_string(),
                            3 => port::default_idle().to_string(),
                            4 => port::default_retry_max().to_string(),
                            5 => port::default_retry_delay().to_string(),
                            6 => port::default_ai_daily().to_string(),
                            _ if (i - 7) % 2 == 0 => port::field_min(fields[(i - 7) / 2]).to_string(),
                            _ => port::field_max(fields[(i - 7) / 2]).to_string(),
                        }
                    }
                    "W" => (port::within(int(args[0]), n(1), n(2)) as u8).to_string(),
                    "C" => text(port::command_check(&s(0))),
                    "D" => text(port::deliver_check(deliver(args[0]), &s(1), &s(2))),
                    "N" => text(port::numbers_check(numbers(args))),
                    "H" => text(port::chain_check(chain(args[0]))),
                    "A" => text(port::check_all(&s(0), numbers(&args[1..5]), deliver(args[5]), &s(6), &s(7),
                        chain(args[8]))),
                    "T" => {
                        let span = port::trim_span(&s(0));
                        format!("{},{}", span.start, span.end)
                    }
                    "P" => (port::keep_prefix(n(0) != 0, &s(1)) as u8).to_string(),
                    "M" => {
                        let patch = match n(0) {
                            0 => port::Patch::Absent,
                            1 => port::Patch::Value,
                            _ => port::Patch::Null,
                        };
                        match port::merge_pick(patch, n(1) != 0) {
                            port::Pick::Default => "default",
                            port::Pick::Stored => "stored",
                            port::Pick::Patch => "patch",
                            port::Pick::Removed => "removed",
                        }.to_string()
                    }
                    _ => panic!("unknown fixture {op}"),
                }
            }
        }
    };
}

host!(hand_host, hand);
#[cfg(not(hand_only))]
host!(pruv_host, pruv);

#[cfg(not(hand_only))]
macro_rules! cell {
    ($name:ident, $lane:ident) => {
        #[inline(never)]
        fn $name(cell: &str, commands: &[String]) {
            use $lane as port;
            match cell {
                "command_L" => {
                    for i in 0..100_000 {
                        black_box(port::command_check(black_box(commands[i % 4].as_str())));
                    }
                }
                "check_all_M" => {
                    for _ in 0..100_000 {
                        let (command, session, prefix) = black_box((" echo\tready ", " lair-42 ", "result: "));
                        let (idle, retry, delay, daily) = black_box((Some(120), Some(3), Some(5), Some(10)));
                        let (depth, root, hour) = black_box((Some(4), Some(10), Some(30)));
                        let deliver = black_box(port::Deliver::Given(port::Prefix::Text));
                        black_box(port::check_all(command, port::Numbers { idle, retry, delay, daily }, deliver,
                            session, prefix, Some(port::Chain { depth, root, hour })));
                    }
                }
                "merge_pick" => {
                    let patches = [port::Patch::Absent, port::Patch::Value, port::Patch::Null];
                    for i in 0..1_000_000usize {
                        black_box(port::merge_pick(black_box(patches[i % 3]), black_box(i % 2 != 0)));
                    }
                }
                "numbers_M" => {
                    // All valid, then one field bad in turn (value out of range or not an integer).
                    let rows = [
                        [Some(120), Some(3), Some(5), Some(10)],
                        [Some(9), Some(3), Some(5), Some(10)],
                        [Some(120), Some(11), Some(5), Some(10)],
                        [Some(120), Some(3), None, Some(10)],
                        [Some(120), Some(3), Some(5), Some(1001)],
                    ];
                    for i in 0..1_000_000usize {
                        let [idle, retry, delay, daily] = black_box(rows[i % 5]);
                        black_box(port::numbers_check(port::Numbers { idle, retry, delay, daily }));
                    }
                }
                _ => unreachable!(),
            }
        }
    };
}

#[cfg(not(hand_only))]
cell!(hand_cell, hand);
#[cfg(not(hand_only))]
cell!(pruv_cell, pruv);

#[cfg(not(hand_only))]
fn commands() -> [String; 4] {
    ["x".repeat(1999), "é".repeat(2000), "한".repeat(2001), "😀".repeat(1000)]
}

#[cfg(not(hand_only))]
fn timed(lane: &str, cell: &str, commands: &[String]) {
    let run: fn(&str, &[String]) = if lane == "hand" { hand_cell } else { pruv_cell };
    let start = Instant::now();
    run(cell, commands);
    println!("{lane} {cell} {}", start.elapsed().as_nanos());
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let commands = commands();
    for cell in ["command_L", "check_all_M", "merge_pick", "numbers_M"] {
        for round in 0..rounds {
            let order = if round % 2 == 0 { ["hand", "pruv"] } else { ["pruv", "hand"] };
            for lane in order {
                timed(lane, cell, &commands);
            }
        }
    }
}

#[cfg(not(hand_only))]
fn memory(lane: &str, cell: &str) {
    let commands = commands();
    let run: fn(&str, &[String]) = if lane == "hand" { hand_cell } else { pruv_cell };
    let (allocs, live) = (ALLOCS.load(Relaxed), LIVE.load(Relaxed));
    PEAK.store(live, Relaxed);
    run(cell, &commands);
    println!("{} {} {}", ALLOCS.load(Relaxed) - allocs, PEAK.load(Relaxed) - live, max_rss_bytes());
}

fn main() {
    #[cfg(not(hand_only))]
    {
        let args: Vec<_> = std::env::args().collect();
        if args[1] == "perf" {
            perf(args[2].parse().unwrap());
            return;
        }
        if args[1] == "mem" {
            memory(&args[2], &args[3]);
            return;
        }
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        let hand = hand_host::case(words[0], &words[1..]);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{hand}|{}", pruv_host::case(words[0], &words[1..]));
    }
}
