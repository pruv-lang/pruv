#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    let bytes = (0..word.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    if bytes.is_empty() {
        return "-".to_owned();
    }
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").unwrap();
    }
    out
}

// The enum <-> case code conversions live only here (judge.mjs writes and expects these numbers).
macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let args = $args;
        let number = |i: usize| args[i].parse::<i64>().unwrap();
        let size = |i: usize| args[i].parse::<usize>().unwrap();
        let pattern = |i: usize| {
            use $lane::Pattern::*;
            [Haiku, Luna, Mini, FlashLite, Lite, Flash, Small, Terra][size(i)]
        };
        // 0, 1 and 2 are the growing statuses; every other case code is a finished turn.
        let status = |i: usize| match number(i) {
            0 => $lane::Status::Running,
            1 => $lane::Status::WaitingApproval,
            2 => $lane::Status::Stopping,
            _ => $lane::Status::Finished,
        };
        let index = |found: Option<usize>| found.map_or("-1".to_owned(), |i| i.to_string());
        match $op {
            "constant" => [
                $lane::reply_min, $lane::reply_max, $lane::selection_min, $lane::selection_max,
                $lane::quote_chars,
            ][size(0)]().to_string(),
            "match" => i64::from($lane::matches_pattern(&decode(args[0]), pattern(1))).to_string(),
            "model" => {
                let ids = args.iter().map(|word| decode(word)).collect::<Vec<_>>();
                index($lane::lightest_model(&ids))
            }
            "language" => match $lane::language_code(&decode(args[0]), size(1)) {
                $lane::Language::Same => "0",
                $lane::Language::Japanese => "1",
                $lane::Language::Korean => "2",
                $lane::Language::Chinese => "3",
            }.to_owned(),
            "prompt" => encode($lane::summary_prompt(&decode(args[0]), size(1)).as_str().as_bytes()),
            "clean" => encode($lane::clean_reply(&decode(args[0])).as_str().as_bytes()),
            "cut" => encode($lane::cut_units(&decode(args[0]), size(1)).as_str().as_bytes()),
            "latest" => {
                let count = size(0);
                assert_eq!(args.len(), 1 + 2 * count);
                let turns = (0..count)
                    .map(|k| $lane::Turn { status: status(1 + k), has_body: number(1 + count + k) != 0 })
                    .collect::<Vec<_>>();
                index($lane::latest_finished(&turns))
            }
            "body" => match $lane::reply_body((number(0) != 0).then(|| status(1))) {
                $lane::Body::Ok => "0",
                $lane::Body::NoReply => "1",
                $lane::Body::Growing => "2",
            }.to_owned(),
            "selection" => match $lane::selection_check(size(0)) {
                $lane::Selection::Ok => "0",
                $lane::Selection::TooShort => "1",
                $lane::Selection::TooLong => "2",
            }.to_owned(),
            "reply" => match $lane::reply_check(size(0)) {
                $lane::Reply::Ok => "0",
                $lane::Reply::TooShort => "1",
                $lane::Reply::NoReply => "3",
            }.to_owned(),
            op => panic!("Unknown operation: {op}"),
        }
    }};
}

fn cases() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_ascii_whitespace();
        let op = words.next().unwrap();
        let args = words.collect::<Vec<_>>();
        let args = args.as_slice();
        println!("{}|{}", dispatch!(hand, op, args), dispatch!(pruv, op, args));
    }
}

fn time(call: impl FnOnce()) -> u128 {
    let start = Instant::now();
    call();
    start.elapsed().as_nanos()
}

fn perf(rounds: usize, n: usize) {
    let texts = (0..n).map(|i| {
        let script = ["ABCあ한字", "ABC한字", "ABC漢字漢", "ABCdef"][i % 4];
        (format!("{script} {i} 🙂"), script.chars().count())
    }).collect::<Vec<_>>();
    let ids = (0..n).map(|i| {
        (0..20).map(|j| {
            let model = if j == i % 20 { "luna" } else { "other" };
            format!("provider-{model}-{i}-{j}")
        }).collect::<Vec<_>>()
    }).collect::<Vec<_>>();
    let replies = (0..n).map(|i| format!(" \t~~~md\n - result {i} 한글 \r\n``` \n"))
        .collect::<Vec<_>>();

    macro_rules! language {
        ($lane:ident) => {
            for (text, letters) in &texts {
                black_box($lane::language_code(black_box(text), *letters));
            }
        };
    }
    macro_rules! model {
        ($lane:ident) => {
            for list in &ids {
                black_box($lane::lightest_model(black_box(list)));
            }
        };
    }
    macro_rules! clean {
        ($lane:ident) => {
            for text in &replies {
                black_box($lane::clean_reply(black_box(text)));
            }
        };
    }
    macro_rules! measure {
        ($lane:ident, $round:expr) => {
            println!("{} {} language {}", $round, stringify!($lane), time(|| { language!($lane); }));
            println!("{} {} model {}", $round, stringify!($lane), time(|| { model!($lane); }));
            println!("{} {} clean {}", $round, stringify!($lane), time(|| { clean!($lane); }));
        };
    }
    for round in 0..rounds {
        if round % 2 == 0 {
            measure!(hand, round);
            measure!(pruv, round);
        } else {
            measure!(pruv, round);
            measure!(hand, round);
        }
    }
    // Allocations and peak heap above the inputs, one pass per cell: `mem <lane> <cell> <allocs> <peak bytes>`.
    macro_rules! memory {
        ($lane:ident, $cell:ident) => {{
            let base = LIVE.load(Ordering::Relaxed);
            PEAK.store(base, Ordering::Relaxed);
            ALLOCS.store(0, Ordering::Relaxed);
            $cell!($lane);
            let allocs = ALLOCS.load(Ordering::Relaxed);
            let peak = PEAK.load(Ordering::Relaxed) - base;
            println!("mem {} {} {} {}", stringify!($lane), stringify!($cell), allocs, peak);
        }};
    }
    memory!(hand, language);
    memory!(pruv, language);
    memory!(hand, model);
    memory!(pruv, model);
    memory!(hand, clean);
    memory!(pruv, clean);
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        mode => panic!("Unknown mode: {mode}"),
    }
}
