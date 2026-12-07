#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

mod solution {
    use super::{hand, sol, WireCode};
    // The LLVM entry record carries its own enum copy (sol::pruv_elements::SummaryKind).
    #[cfg(llvm)]
    use sol::pruv_elements as summary_abi;
    #[cfg(not(llvm))]
    use sol as summary_abi;

    macro_rules! map_enum {
        ($value:expr, $from:ident => $to:ident, $ty:ident { $($variant:ident),+ }) => {
            match $value {
                $($from::$ty::$variant => $to::$ty::$variant,)+
            }
        };
    }

    fn span(r: sol::Span) -> hand::Span {
        hand::Span { start: r.start.try_into().unwrap(), end: r.end.try_into().unwrap() }
    }

    pub fn classify(text: &str) -> hand::FailureKind {
        map_enum!(sol::classify(text), sol => hand, FailureKind { Missing, Old, NoAccess, LoggedOut, RateLimit, Other })
    }

    pub fn rate_limit_at(text: &str) -> Option<hand::Span> {
        sol::rate_limit_at(text).map(span)
    }

    pub fn parse_remote_url(text: &str) -> Option<hand::Remote> {
        sol::parse_remote_url(text).map(|r| hand::Remote {
            host: span(r.host), owner: span(r.owner), repo: span(r.repo),
        })
    }

    pub fn host_login(present: bool, state: &str, source: &str) -> hand::LoginState {
        map_enum!(sol::host_login(present, state, source), sol => hand, LoginState {
            NoEntry, Success, EnvToken, BadState, UnspecifiedBadState
        })
    }

    pub fn failure_status(kind: hand::FailureKind) -> hand::FailureStatus {
        let kind = map_enum!(kind, hand => sol, FailureKind { Missing, Old, NoAccess, LoggedOut, RateLimit, Other });
        map_enum!(sol::failure_status(kind), sol => hand, FailureStatus { NoAccess, LoggedOut, GhMissing, Error })
    }

    pub fn interpret_kind(object: bool, type_name: &str) -> Option<hand::CheckKind> {
        sol::interpret_kind(object, type_name).map(|kind| {
            map_enum!(kind, sol => hand, CheckKind { CheckRun, StatusContext })
        })
    }

    pub fn action_ids(url: &str) -> Option<hand::ActionIds> {
        sol::action_ids(url).map(|r| hand::ActionIds {
            run: span(r.run), job: r.job.map(span),
        })
    }

    pub fn check_bucket(kind: hand::CheckKind, status: &str, conclusion: &str, state: &str) -> hand::Bucket {
        let kind = map_enum!(kind, hand => sol, CheckKind { CheckRun, StatusContext });
        map_enum!(sol::check_bucket(kind, status, conclusion, state), sol => hand, Bucket {
            Pass, Fail, Pending, Cancel, Skip, Unknown
        })
    }

    pub fn summarize_checks(buckets: Option<&[hand::Bucket]>) -> hand::Summary {
        let values: Vec<_> = buckets.unwrap_or_default().iter().map(|&bucket| bucket.code()).collect();
        let r = sol::summarize_checks(&values, buckets.is_some());
        hand::Summary {
            kind: map_enum!(r.kind, summary_abi => hand, SummaryKind { Unknown, NoChecks, Fail, Pending, Cancel, Pass, SkipOnly }),
            pass: r.pass, fail: r.fail, pending: r.pending, cancel: r.cancel, skip: r.skip, unknown: r.unknown,
        }
    }
}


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

trait WireCode {
    fn code(self) -> i64;
}

macro_rules! wire_codes {
    ($ty:ident { $($variant:ident = $code:literal),+ }) => {
        impl WireCode for hand::$ty {
            fn code(self) -> i64 {
                match self {
                    $(Self::$variant => $code,)+
                }
            }
        }
    };
}

wire_codes!(FailureKind { Missing = 0, Old = 1, NoAccess = 2, LoggedOut = 3, RateLimit = 4, Other = 5 });
wire_codes!(FailureStatus { NoAccess = 0, LoggedOut = 1, GhMissing = 2, Error = 3 });
wire_codes!(LoginState { NoEntry = 0, Success = 1, EnvToken = 2, BadState = 3, UnspecifiedBadState = 4 });
wire_codes!(CheckKind { CheckRun = 1, StatusContext = 2 });
wire_codes!(Bucket { Pass = 0, Fail = 1, Pending = 2, Cancel = 3, Skip = 4, Unknown = 5 });
wire_codes!(SummaryKind { Unknown = 0, NoChecks = 1, Fail = 2, Pending = 3, Cancel = 4, Pass = 5, SkipOnly = 6 });

fn failure_kind(code: i64) -> hand::FailureKind {
    match code {
        0 => hand::FailureKind::Missing,
        1 => hand::FailureKind::Old,
        2 => hand::FailureKind::NoAccess,
        3 => hand::FailureKind::LoggedOut,
        4 => hand::FailureKind::RateLimit,
        _ => hand::FailureKind::Other,
    }
}

fn bucket(code: i64) -> hand::Bucket {
    match code {
        0 => hand::Bucket::Pass,
        1 => hand::Bucket::Fail,
        2 => hand::Bucket::Pending,
        3 => hand::Bucket::Cancel,
        4 => hand::Bucket::Skip,
        _ => hand::Bucket::Unknown,
    }
}

fn offsets(span: Option<hand::Span>) -> (usize, usize) {
    span.map_or((0, 0), |r| (r.start, r.end))
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        let answer = match words.next().unwrap() {
            "classify" => {
                let text = field(&mut words);
                let kind = $lane::classify(&text);
                let span = if kind == hand::FailureKind::RateLimit { $lane::rate_limit_at(&text) } else { None };
                let (start, end) = offsets(span);
                format!("{} {start} {end}", kind.code())
            }
            "iso" => {
                let (start, end) = offsets($lane::rate_limit_at(&field(&mut words)));
                format!("{start} {end}")
            }
            "remote" => {
                match $lane::parse_remote_url(&field(&mut words)) {
                    Some(r) => format!("{} {} {} {} {} {}", r.host.start, r.host.end,
                        r.owner.start, r.owner.end, r.repo.start, r.repo.end),
                    None => "0 0 0 0 0 0".into(),
                }
            }
            "login" => $lane::host_login(num(&mut words) != 0, &field(&mut words), &field(&mut words)).code().to_string(),
            "failure" => $lane::failure_status(failure_kind(num(&mut words))).code().to_string(),
            "bucket" => {
                let kind = if num(&mut words) == 1 { hand::CheckKind::CheckRun } else { hand::CheckKind::StatusContext };
                let status = field(&mut words);
                let conclusion = field(&mut words);
                let state = field(&mut words);
                $lane::check_bucket(kind, &status, &conclusion, &state).code().to_string()
            }
            "summary" => {
                let known = num(&mut words) != 0;
                let buckets: Vec<_> = words.by_ref().map(|x| bucket(x.parse().unwrap())).collect();
                let r = $lane::summarize_checks(known.then_some(buckets.as_slice()));
                format!("{} {} {} {} {} {} {}", r.kind.code(), r.pass, r.fail, r.pending, r.cancel, r.skip, r.unknown)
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
                if let Some(kind) = $lane::interpret_kind(object, &type_name) {
                    let (name, url) = match kind {
                        hand::CheckKind::CheckRun => (&name, &details),
                        hand::CheckKind::StatusContext => (&context, &target),
                    };
                    let (run, job) = $lane::action_ids(url).map_or((None, None), |r| (Some(r.run), r.job));
                    let (run_start, run_end) = offsets(run);
                    let (job_start, job_end) = offsets(job);
                    let bucket = $lane::check_bucket(kind, &status, &conclusion, &state).code();
                    format!("{} {} {} {} {} {} {bucket} {run_start} {run_end} {job_start} {job_end}",
                        kind.code(), hex(name), hex(url), hex(&status), hex(&conclusion), hex(&state))
                } else {
                    "0".into()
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

macro_rules! smoke_summary {
    (hand, $cell:expr, $rounds:expr) => {{
        let values: Vec<_> = (0..100000).map(|i| bucket(i % 6)).collect();
        measure($cell, "hand", $rounds, 20, || {
            black_box(hand::summarize_checks(black_box(Some(values.as_slice()))));
        });
    }};
    (sol, $cell:expr, $rounds:expr) => {{
        let values: Vec<_> = (0..100000).map(|i| i % 6).collect();
        measure($cell, "sol", $rounds, 20, || {
            black_box(sol::summarize_checks(black_box(&values), true));
        });
    }};
}

macro_rules! smoke {
    ($lane:ident, $check_kind:expr, $cell:expr, $rounds:expr) => {{
        let lane = stringify!($lane);
        match $cell {
            "classify_L" => {
                let mut input = "x".repeat(1048576 - "HTTP 404".len());
                input.push_str("HTTP 404");
                measure($cell, lane, $rounds, 1, || { black_box($lane::classify(black_box(&input))); });
            }
            "remote_M" => {
                let input = format!(" ssh://me@EXAMPLE.NET:22/{}/repo.git/ ", "owner".repeat(10));
                measure($cell, lane, $rounds, 1000, || { black_box($lane::parse_remote_url(black_box(&input))); });
            }
            "summary_L" => {
                smoke_summary!($lane, $cell, $rounds);
            }
            "bucket_tiny" => {
                measure($cell, lane, $rounds, 100000, || {
                    black_box($lane::check_bucket(black_box($check_kind), black_box("completed"), black_box("timed_out"), black_box("")));
                });
            }
            "login_tiny" => {
                measure($cell, lane, $rounds, 100000, || {
                    black_box($lane::host_login(black_box(true), black_box("error"), black_box("GH_TOKEN")));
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
            Some("hand") => smoke!(hand, hand::CheckKind::CheckRun, args[4].as_str(), rounds),
            Some("pruv") => smoke!(sol, sol::CheckKind::CheckRun, args[4].as_str(), rounds),
            None => for cell in cells { smoke!(hand, hand::CheckKind::CheckRun, cell, rounds); smoke!(sol, sol::CheckKind::CheckRun, cell, rounds); },
            _ => panic!("unknown lane"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", case!(hand, line), case!(solution, line));
    }
}
