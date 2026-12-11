#![allow(dead_code, unused_imports)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grow(size: usize) {
    let live = LIVE.fetch_add(size, Ordering::Relaxed) + size;
    PEAK.fetch_max(live, Ordering::Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        grow(layout.size());
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        System.dealloc(p, layout)
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        grow(size);
        System.realloc(p, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn number<'a>(words: &mut impl Iterator<Item = &'a str>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

fn flag<'a>(words: &mut impl Iterator<Item = &'a str>) -> bool {
    match words.next().unwrap() {
        "0" => false,
        "1" => true,
        token => panic!("bad boolean token {token}"),
    }
}

fn size<'a>(words: &mut impl Iterator<Item = &'a str>) -> usize {
    words.next().unwrap().parse().unwrap()
}

/// `none`, or the payload read by `read` after a `some` word.
fn option<'a, I: Iterator<Item = &'a str>, T>(words: &mut I, read: impl FnOnce(&mut I) -> T) -> Option<T> {
    match words.next().unwrap() {
        "none" => None,
        "some" => Some(read(words)),
        token => panic!("bad option token {token}"),
    }
}

fn text<'a>(words: &mut impl Iterator<Item = &'a str>) -> String {
    decode(words.next().unwrap())
}

/// Each lane has its own enum and record types, so a word naming one is parsed inside the lane.
macro_rules! parser {
    ($name:ident, $type:ident, $($variant:ident),+) => {
        macro_rules! $name {
            ($m:ident, $word:expr) => {
                match $word {
                    $(stringify!($variant) => $m::$type::$variant,)+
                    token => panic!("bad variant {token}"),
                }
            };
        }
    };
}
parser!(event_state, EventState, Pending, Waiting, Closed);
parser!(script_result, ScriptResult, Unchanged, Done, Judge, Human, Retry);
parser!(run_cause_of, RunCause, Time, Resume, Boot, Manual);
parser!(settle_kind_of, SettleKind, Closed, Done, Judge, Exhausted, Human, GaveUp, Retry);

/// Returns hand and Pruv values as `Debug` text, or only hand under hand_only.
fn run(line: &str) -> String {
    let (kind, args) = line.split_once(':').unwrap();
    let mut words = args.split_whitespace();
    macro_rules! both {
        ($m:ident => $body:expr) => {{
            let h = {
                use crate::hand as $m;
                format!("{:?}", $body)
            };
            #[cfg(hand_only)]
            let result = h;
            #[cfg(not(hand_only))]
            let result = {
                let p = {
                    use crate::pruv as $m;
                    format!("{:?}", $body)
                };
                format!("{h}|{p}")
            };
            result
        }};
    }
    // Same argument list for both lanes.
    macro_rules! call {
        ($call:ident($($arg:expr),* $(,)?)) => {
            both!(m => m::$call($($arg),*))
        };
    }
    let w = &mut words;
    let result = match kind {
        "retry_later_ms" => call!(retry_later_ms()),
        "trace_steps" => call!(trace_steps()),
        "manual_cause" => call!(manual_cause()),
        "run_cause" => {
            let cause = option(w, |w| w.next().unwrap());
            both!(m => m::run_cause(cause.map(|c| run_cause_of!(m, c))))
        }
        "pump_gate" => {
            let (closed, closing, running) = (flag(w), flag(w), flag(w));
            call!(pump_gate(closed, closing, running))
        }
        "pump_hold" => {
            let (commit_ok, waiting) = (flag(w), flag(w));
            call!(pump_hold(commit_ok, waiting))
        }
        "pump_ready" => {
            let (has_settings, has_task) = (flag(w), flag(w));
            call!(pump_ready(has_settings, has_task))
        }
        "pump_head" => {
            let head = option(w, |w| w.next().unwrap());
            let (claimed, manual) = (flag(w), flag(w));
            let next_at = option(w, |w| number(w));
            let (now, blocked) = (number(w), flag(w));
            both!(m => m::pump_head(head.map(|s| event_state!(m, s)), claimed, manual, next_at, now, blocked))
        }
        "arm_plan" => {
            let (closed, at_ms, now_ms) = (flag(w), number(w), number(w));
            call!(arm_plan(closed, at_ms, now_ms))
        }
        "launch_ready" => {
            let (has_settings, has_task) = (flag(w), flag(w));
            call!(launch_ready(has_settings, has_task))
        }
        "launch_head" => {
            let (aborted, closing, session, deliver) = (flag(w), flag(w), flag(w), flag(w));
            call!(launch_head(aborted, closing, session, deliver))
        }
        "launch_tail" => {
            let (delivered, aborted, closing, scheduled) = (flag(w), flag(w), flag(w), flag(w));
            call!(launch_tail(delivered, aborted, closing, scheduled))
        }
        "launch_keep" => {
            let aborted = option(w, |w| flag(w));
            let (closed, gen_now, gen_start) = (flag(w), size(w), size(w));
            call!(launch_keep(aborted, closed, gen_now, gen_start))
        }
        "run_result" => {
            let timed_out = flag(w);
            let res = w.next().unwrap();
            both!(m => m::run_result(timed_out, script_result!(m, res)))
        }
        "crash_keep" => {
            let (closed, gen_now, gen_start) = (flag(w), size(w), size(w));
            call!(crash_keep(closed, gen_now, gen_start))
        }
        "crash_attempts" => {
            let attempts = size(w);
            call!(crash_attempts(attempts))
        }
        "finally_plan" => {
            let woken = option(w, |w| size(w));
            let (gen_now, gen_start, enabled) = (size(w), size(w), flag(w));
            call!(finally_plan(woken, gen_now, gen_start, enabled))
        }
        "settle_exhausted" => {
            let res = w.next().unwrap();
            let (attempts, retry_max, deliver_failed) = (size(w), size(w), flag(w));
            both!(m => m::settle_exhausted(script_result!(m, res), attempts, retry_max, deliver_failed))
        }
        "settle_kind" => {
            let res = w.next().unwrap();
            let (attempts, retry_max, deliver_failed) = (size(w), size(w), flag(w));
            both!(m => m::settle_kind(script_result!(m, res), attempts, retry_max, deliver_failed))
        }
        "settle_state" => {
            let kind = w.next().unwrap();
            both!(m => m::settle_state(settle_kind_of!(m, kind)))
        }
        "retry_after_ms" => {
            let (delay_s, next_attempts) = (number(w), size(w));
            call!(retry_after_ms(delay_s, next_attempts))
        }
        "first_differs" => {
            let (first, shot) = (text(w), text(w));
            call!(first_differs(&first, &shot))
        }
        "failed_step_n" => {
            let recent_n = option(w, |w| size(w));
            let steps_len = size(w);
            call!(failed_step_n(recent_n, steps_len))
        }
        "judge_mask" => {
            let (a, b, c, d) = (flag(w), flag(w), flag(w), flag(w));
            let (e, f, g, h) = (flag(w), flag(w), flag(w), flag(w));
            call!(judge_mask(a, b, c, d, e, f, g, h))
        }
        "trace_plan" => {
            let res = w.next().unwrap();
            let (failed, crashed, note, first_diff, shot) = (flag(w), flag(w), flag(w), flag(w), flag(w));
            both!(m => m::trace_plan(script_result!(m, res), failed, crashed, note, first_diff, shot))
        }
        "trace_start" => {
            let recent = option(w, |w| size(w));
            let steps_len = size(w);
            call!(trace_start(recent, steps_len))
        }
        "trace_n" => {
            let recent_n = option(w, |w| size(w));
            let index = size(w);
            call!(trace_n(recent_n, index))
        }
        "commit_plan" => {
            let (has_work, has_event) = (flag(w), flag(w));
            let state = w.next().unwrap();
            let saved = option(w, |w| w.next().unwrap());
            let (closed_cb, judge, closed, finish) = (flag(w), flag(w), flag(w), flag(w));
            both!(m => m::commit_plan(has_work, has_event, event_state!(m, state), saved.map(|r| script_result!(m, r)),
                closed_cb, judge, closed, finish))
        }
        "commit_report" => {
            let reported = flag(w);
            call!(commit_report(reported))
        }
        "close_unsaved_plan" => {
            let has_work = flag(w);
            let event = option(w, |w| w.next().unwrap());
            let (pending, waiting, closed_set, closed) = (flag(w), flag(w), flag(w), flag(w));
            both!(m => m::close_unsaved_plan(has_work, event.map(|s| event_state!(m, s)),
                m::StateSet { pending, waiting, closed: closed_set }, closed))
        }
        "stop_plan" => {
            let (has_slot, closed) = (flag(w), flag(w));
            call!(stop_plan(has_slot, closed))
        }
        "gen_bump" => {
            let epoch = size(w);
            call!(gen_bump(epoch))
        }
        "come_back_verdict" => {
            let head = option(w, |w| text(w));
            let waiting = option(w, |w| text(w));
            let person = flag(w);
            // Hand takes `Option<&str>`; the Pruv entry takes `&Option<String>` (GAPS LMAPADZ-G1).
            let h = format!("{:?}", hand::come_back_verdict(head.as_deref(), waiting.as_deref(), person));
            #[cfg(hand_only)]
            let result = h;
            #[cfg(not(hand_only))]
            let result = format!("{h}|{:?}", pruv::come_back_verdict(&head, &waiting, person));
            result
        }
        "fold_pump" => {
            let (n, seed) = (size(w), number(w));
            call!(fold_pump(n, seed))
        }
        "fold_settle" => {
            let (n, seed) = (size(w), number(w));
            call!(fold_settle(n, seed))
        }
        "fold_both" => {
            let (n, seed) = (size(w), number(w));
            call!(fold_both(n, seed))
        }
        "fold_sequence" => {
            let (n, seed) = (size(w), number(w));
            call!(fold_sequence(n, seed))
        }
        _ => panic!("bad case kind {kind}"),
    };
    assert!(words.next().is_none(), "extra arguments for {kind}");
    result
}

fn cases() {
    for line in io::stdin().lock().lines() {
        println!("{}", run(&line.unwrap()));
    }
}

/// Nanoseconds, allocations, and peak heap bytes above the starting level.
fn measure<T>(reps: usize, mut f: impl FnMut() -> T) -> (u128, u64, usize) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..reps {
        black_box(f());
    }
    let ns = start.elapsed().as_nanos();
    (ns, ALLOCS.load(Ordering::Relaxed) - before, PEAK.load(Ordering::Relaxed) - base)
}

#[cfg(not(hand_only))]
fn max_rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("VmHWM:").map(|v| v.trim_end_matches("kB").trim().parse().unwrap())))
        .unwrap_or(0)
}

#[cfg(not(hand_only))]
macro_rules! cell_call {
    ($lane:ident, $measure:ident, $cell:expr, $batches:expr, $round:expr) => {
        match $cell {
            "fold_both_M" => $measure($batches, || {
                let (n, seed) = black_box((100_000, 7 + $round as i64));
                $lane::fold_both(n, seed)
            }),
            "fold_sequence_L" => $measure($batches, || {
                let (n, seed) = black_box((500_000, 11 + $round as i64));
                $lane::fold_sequence(n, seed)
            }),
            "pump_head_tiny" => $measure($batches, || {
                let (claimed, manual, next, now, blocked) = black_box((false, false, Some(100), 100, false));
                let head = black_box(Some($lane::EventState::Pending));
                $lane::pump_head(head, claimed, manual, next, now, blocked) as i64
            }),
            "settle_kind_tiny" => $measure($batches, || {
                let result = black_box($lane::ScriptResult::Retry);
                let (attempts, max, deliver_failed) = black_box((2, 3, false));
                $lane::settle_kind(result, attempts, max, deliver_failed) as i64
            }),
            _ => panic!("bad perf cell {}", $cell),
        }
    };
}

#[cfg(not(hand_only))]
fn evaluate<T>(_batches: usize, mut f: impl FnMut() -> T) -> T { f() }

#[cfg(not(hand_only))]
fn batches(cell: &str, reps: usize) -> usize {
    // Keep the large folds to one call per sample and use batches for tiny decisions.
    if cell.starts_with("fold_") { 1 } else { reps * 100 }
}

#[cfg(not(hand_only))]
fn perf(cell: &str, rounds: usize, reps: usize) {
    assert!(rounds > 0 && reps > 0);
    let batches = batches(cell, reps);
    for round in 0..rounds {
        assert_eq!(cell_call!(hand, evaluate, cell, batches, round), cell_call!(pruv, evaluate, cell, batches, round));
        let samples = if round % 2 == 0 {
            [("hand", cell_call!(hand, measure, cell, batches, round)), ("pruv", cell_call!(pruv, measure, cell, batches, round))]
        } else {
            [("pruv", cell_call!(pruv, measure, cell, batches, round)), ("hand", cell_call!(hand, measure, cell, batches, round))]
        };
        for (lane, (ns, allocs, peak)) in samples {
            println!("{cell} {lane} {} {} {peak}", ns as f64 / batches as f64, allocs as f64 / batches as f64);
        }
    }
}

/// One lane in its own process, for the maximum resident size.
#[cfg(not(hand_only))]
fn rss(cell: &str, lane: &str, reps: usize) {
    let batches = batches(cell, reps);
    match lane {
        "hand" => { cell_call!(hand, measure, cell, batches, 0); }
        "pruv" => { cell_call!(pruv, measure, cell, batches, 0); }
        _ => panic!("bad lane {lane}"),
    }
    println!("{}", max_rss_kb());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => cases(),
        #[cfg(not(hand_only))]
        Some("perf") => perf(&args[2], args[3].parse().unwrap(), args[4].parse().unwrap()),
        #[cfg(not(hand_only))]
        Some("rss") => rss(&args[2], &args[3], args[4].parse().unwrap()),
        _ => panic!("usage: cases | perf <cell> <rounds> <reps> | rss <cell> <lane> <reps>"),
    }
}
