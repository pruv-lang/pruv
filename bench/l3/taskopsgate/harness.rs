#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod port;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(size: usize) {
    CALLS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            allocated(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let updated = System.realloc(ptr, layout, size);
        if !updated.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            allocated(size);
        }
        updated
    }
}

#[global_allocator]
static ALLOC: Meter = Meter;


use hand::Op;

fn scalar<T: std::str::FromStr>(token: &str) -> T {
    token.parse().ok().expect("scalar")
}

fn optional<T: std::str::FromStr>(token: &str) -> Option<T> {
    token.strip_prefix('+').map(scalar).or_else(|| {
        assert_eq!(token, "none");
        None
    })
}

// Narrow optional arguments (`Option<usize>`): by value on hand and rs/rust, `&PruvOption<usize>` on rs/llvm.
macro_rules! hand_len { ($value:expr) => { $value } }
#[cfg(not(pruv_llvm))]
macro_rules! port_len { ($value:expr) => { $value } }
#[cfg(pruv_llvm)]
macro_rules! port_len { ($value:expr) => { &pruv_len($value) } }
#[cfg(pruv_llvm)]
fn pruv_len(value: Option<usize>) -> port::pruv_elements::PruvOption<usize> {
    match value {
        Some(n) => port::pruv_elements::PruvOption::Some(n),
        None => port::pruv_elements::PruvOption::None,
    }
}

macro_rules! operation {
    ($lane:ident, $len:ident, $op:expr, $fields:expr) => {{
        use $lane::{
            TextList, Headers, read_op_valid, click_op_valid, wait_op_valid, evaluate_op_valid,
            fetch_op_valid, fill_op_valid, press_op_valid, goto_op_valid, handoff_show_op_valid,
            clear_site_data_op_valid, screenshot_op_valid, cookies_op_valid, other_op_valid,
        };
        let mut next = || $fields.next().expect("fact");
        match $op {
            Op::Read => read_op_valid(
                scalar(next()),
                TextList { count: scalar(next()), max_len: scalar(next()), all_nonempty: scalar(next()) },
                TextList { count: scalar(next()), max_len: scalar(next()), all_nonempty: scalar(next()) },
                optional(next()), optional(next()),
            ),
            Op::Click => click_op_valid(scalar(next()), $len!(optional(next())), optional(next()), optional(next()), optional(next())),
            Op::Wait => wait_op_valid(
                scalar(next()), $len!(optional(next())), $len!(optional(next())), $len!(optional(next())), optional(next()),
            ),
            Op::Evaluate => evaluate_op_valid(scalar(next())),
            Op::Fetch => fetch_op_valid(
                scalar(next()), scalar(next()), scalar(next()), $len!(optional(next())),
                Headers {
                    count: scalar(next()), max_name: scalar(next()), max_value: scalar(next()),
                    all_names_nonempty: scalar(next()),
                },
            ),
            Op::Fill => fill_op_valid(scalar(next()), scalar(next()), scalar(next())),
            Op::Press => press_op_valid(scalar(next())),
            Op::Goto => goto_op_valid(scalar(next())),
            Op::HandoffShow => handoff_show_op_valid(scalar(next())),
            Op::ClearSiteData => clear_site_data_op_valid(scalar(next())),
            Op::Screenshot => screenshot_op_valid(),
            Op::Cookies => cookies_op_valid(),
            Op::Other => other_op_valid(),
        }
    }};
}

macro_rules! outcome {
    ($lane:ident, $len:ident, $sent:expr, $error:expr, $matched:expr) => {{
        use $lane::{ErrKind, SentFlag, outcome_of};
        let sent = match $sent {
            "true" => SentFlag::True,
            "false" => SentFlag::False,
            "other" => SentFlag::Other,
            _ => panic!("sent flag"),
        };
        let error = match $error {
            "ambiguous" => ErrKind::Ambiguous,
            "timeout" => ErrKind::Timeout,
            "other" => ErrKind::Other,
            _ => panic!("error kind"),
        };
        outcome_of(sent, error, $len!(optional($matched)))
    }};
}

macro_rules! verdict {
    ($lane:ident, $outcome:expr) => {{
        use $lane::Outcome;
        match $outcome {
            Outcome::Sent => "sent".to_owned(),
            Outcome::Ambiguous(n) => format!("ambiguous:{n}"),
            Outcome::Timeout => "timeout".to_owned(),
            Outcome::NotFound => "not-found".to_owned(),
            Outcome::Failed => "failed".to_owned(),
        }
    }};
}

fn encode(text: &str) -> String {
    use std::fmt::Write;
    let mut token = String::from("x");
    for byte in text.bytes() {
        write!(token, "{byte:02x}").unwrap();
    }
    token
}

fn cases() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        match fields.next().unwrap() {
            "outcome" => {
                let sent = fields.next().unwrap();
                let error = fields.next().unwrap();
                let matched = fields.next().unwrap();
                let hand = verdict!(hand, outcome!(hand, hand_len, sent, error, matched));
                let port = verdict!(port, outcome!(port, port_len, sent, error, matched));
                writeln!(out, "{hand}|{port}").unwrap();
            }
            "fit" => {
                let size = scalar(fields.next().unwrap());
                writeln!(out, "{}|{}", hand::fit_result(size), port::fit_result(size)).unwrap();
            }
            "guard" => {
                let deadline = scalar(fields.next().unwrap());
                let hand = encode(&hand::guard_script(deadline));
                #[cfg(pruv_guard)]
                let port = encode(&port::guard_script(deadline));
                #[cfg(not(pruv_guard))]
                let port = "unported";
                writeln!(out, "{hand}|{port}").unwrap();
            }
            name => {
                let op = match name {
                    "read" => Op::Read,
                    "click" => Op::Click,
                    "wait" => Op::Wait,
                    "evaluate" => Op::Evaluate,
                    "fetch" => Op::Fetch,
                    "fill" => Op::Fill,
                    "press" => Op::Press,
                    "goto" => Op::Goto,
                    "handoff-show" => Op::HandoffShow,
                    "clear-site-data" => Op::ClearSiteData,
                    "screenshot" => Op::Screenshot,
                    "cookies" => Op::Cookies,
                    "other" => Op::Other,
                    _ => panic!("unknown operation {name}"),
                };
                let mut hand_fields = fields.clone();
                let hand = operation!(hand, hand_len, op, hand_fields);
                let port = operation!(port, port_len, op, fields);
                assert!(hand_fields.next().is_none());
                writeln!(out, "{hand}|{port}").unwrap();
            }
        }
        assert!(fields.next().is_none());
    }
}

fn measure(work: impl FnOnce()) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    CALLS.store(0, Relaxed);
    let start = Instant::now();
    work();
    println!("{} {} {}", start.elapsed().as_nanos(), CALLS.load(Relaxed), PEAK.load(Relaxed) - baseline);
}

fn perf(lane: &str, cell: &str) {
    macro_rules! read {
        ($module:ident) => {{
            let selectors = $module::TextList { count: 200, max_len: 1000, all_nonempty: true };
            let attrs = $module::TextList { count: 20, max_len: 100, all_nonempty: true };
            measure(|| for _ in 0..1_000_000 {
                black_box($module::read_op_valid(black_box(true), black_box(selectors), black_box(attrs), None, black_box(Some(500))));
            });
        }};
    }
    macro_rules! outcomes {
        ($module:ident, $len:ident) => {
            measure(|| for n in 0..1_000_000usize {
                black_box($module::outcome_of(black_box($module::SentFlag::False), black_box($module::ErrKind::Ambiguous), $len!(black_box(Some(n)))));
            })
        };
    }
    match (lane, cell) {
        ("hand", "read_op_valid") => read!(hand),
        ("pruv", "read_op_valid") => read!(port),
        ("hand", "outcome_of") => outcomes!(hand, hand_len),
        ("pruv", "outcome_of") => outcomes!(port, port_len),
        ("hand", "guard_script") => measure(|| for _ in 0..1_000 {
            black_box(hand::guard_script(black_box(1_800_000_000_000.5)));
        }),
        #[cfg(pruv_guard)]
        ("pruv", "guard_script") => measure(|| for _ in 0..1_000 {
            black_box(port::guard_script(black_box(1_800_000_000_000.5)));
        }),
        _ => panic!("unknown lane or cell"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_] => cases(),
        [_, mode, lane, cell] if mode == "perf" => perf(lane, cell),
        _ => panic!("expected perf <hand|pruv> <cell>"),
    }
}
