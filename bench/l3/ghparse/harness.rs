#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(size: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    PEAK.fetch_max(LIVE.fetch_add(size, Relaxed) + size, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc(layout);
        if !p.is_null() { allocated(layout.size()); }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(p, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn hex(s: &str) -> String {
    if s.is_empty() { return "-".into(); }
    let mut result = String::with_capacity(s.len() * 2);
    for b in s.bytes() { write!(result, "{b:02x}").unwrap(); }
    result
}

fn field(words: &mut std::str::SplitAsciiWhitespace<'_>) -> String {
    let word = words.next().unwrap();
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn num(words: &mut std::str::SplitAsciiWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        let answer = match words.next().unwrap() {
            "classify" => {
                let text = field(&mut words);
                let code = $lane::classify_code(&text);
                if code == 4 {
                    let r = $lane::rate_limit_at(&text);
                    format!("{code} {} {}", r.start, r.end)
                } else {
                    format!("{code} 0 0")
                }
            }
            "iso" => {
                let r = $lane::rate_limit_at(&field(&mut words));
                format!("{} {}", r.start, r.end)
            }
            "remote" => {
                let r = $lane::parse_remote_url(&field(&mut words));
                format!("{} {} {} {} {} {}", r.host_start, r.host_end, r.owner_start, r.owner_end, r.repo_start, r.repo_end)
            }
            "login" => $lane::host_login_code(num(&mut words) != 0, &field(&mut words), &field(&mut words)).to_string(),
            "failure" => $lane::failure_status_code(num(&mut words)).to_string(),
            "bucket" => {
                let kind = num(&mut words);
                let status = field(&mut words);
                let conclusion = field(&mut words);
                let state = field(&mut words);
                $lane::check_bucket(kind, &status, &conclusion, &state).to_string()
            }
            "summary" => {
                let known = num(&mut words) != 0;
                let buckets: Vec<i64> = words.by_ref().map(|x| x.parse().unwrap()).collect();
                let r = $lane::summarize_checks(&buckets, known);
                format!("{} {} {} {} {} {} {}", r.code, r.pass, r.fail, r.pending, r.cancel, r.skip, r.unknown)
            }
            "interpret" => {
                let object = num(&mut words) != 0;
                let type_name = field(&mut words);
                let name = field(&mut words);
                let context = field(&mut words);
                let details = field(&mut words);
                let target = field(&mut words);
                let status = field(&mut words);
                let conclusion = field(&mut words);
                let state = field(&mut words);
                let kind = $lane::interpret_kind(object, &type_name);
                if kind == 0 { "0".into() } else {
                    let (name, url) = if kind == 1 { (&name, &details) } else { (&context, &target) };
                    let r = $lane::action_ids(url);
                    let bucket = $lane::check_bucket(kind, &status, &conclusion, &state);
                    format!("{kind} {} {} {} {} {} {bucket} {} {} {} {}",
                        hex(name), hex(url), hex(&status), hex(&conclusion), hex(&state),
                        r.run_start, r.run_end, r.job_start, r.job_end)
                }
            }
            op => panic!("unknown operation {op}"),
        };
        assert!(words.next().is_none());
        answer
    }};
}

fn measure(cell: &str, lane: &str, rounds: usize, calls: usize, mut call: impl FnMut()) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    ALLOCS.store(0, Relaxed);
    let start = Instant::now();
    for _ in 0..rounds {
        for _ in 0..calls { call(); }
    }
    let ns = start.elapsed().as_nanos() as f64 / (rounds * calls) as f64;
    let allocs = ALLOCS.load(Relaxed) as f64 / (rounds * calls) as f64;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    println!("{cell} {lane} {ns:.2} ns/call {allocs:.4} allocs/call {peak} peak heap bytes above inputs");
}

macro_rules! smoke {
    ($lane:ident, $cell:expr, $rounds:expr) => {{
        let lane = stringify!($lane);
        match $cell {
            "classify_L" => {
                let mut input = "x".repeat(1048576 - "HTTP 404".len());
                input.push_str("HTTP 404");
                measure($cell, lane, $rounds, 1, || { black_box($lane::classify_code(black_box(&input))); });
            }
            "remote_M" => {
                let input = format!(" ssh://me@EXAMPLE.NET:22/{}/repo.git/ ", "owner".repeat(10));
                measure($cell, lane, $rounds, 1000, || { black_box($lane::parse_remote_url(black_box(&input))); });
            }
            "summary_L" => {
                let values: Vec<i64> = (0..100000).map(|i| i % 6).collect();
                measure($cell, lane, $rounds, 20, || { black_box($lane::summarize_checks(black_box(&values), true)); });
            }
            "bucket_tiny" => {
                measure($cell, lane, $rounds, 100000, || {
                    black_box($lane::check_bucket(black_box(1), black_box("completed"), black_box("timed_out"), black_box("")));
                });
            }
            "login_tiny" => {
                measure($cell, lane, $rounds, 100000, || {
                    black_box($lane::host_login_code(black_box(true), black_box("error"), black_box("GH_TOKEN")));
                });
            }
            _ => panic!("unknown cell"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("perf") {
        let rounds: usize = args[2].parse().unwrap();
        let cells = ["classify_L", "remote_M", "summary_L", "bucket_tiny", "login_tiny"];
        match args.get(3).map(String::as_str) {
            Some("hand") => smoke!(hand, args[4].as_str(), rounds),
            Some("pruv") => smoke!(sol, args[4].as_str(), rounds),
            None => for cell in cells { smoke!(hand, cell, rounds); smoke!(sol, cell, rounds); },
            _ => panic!("unknown lane"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", case!(hand, line), case!(sol, line));
    }
}
