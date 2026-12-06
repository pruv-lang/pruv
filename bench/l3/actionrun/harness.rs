#![allow(dead_code, unused_imports)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        System.dealloc(p, layout)
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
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

/// Returns hand and Pruv values, or only hand under hand_only.
fn run(line: &str) -> String {
    let (kind, args) = line.split_once(':').unwrap();
    let mut words = args.split_whitespace();
    macro_rules! both {
        ($call:ident($($arg:expr),* $(,)?)) => {{
            let h = hand::$call($($arg),*);
            #[cfg(hand_only)]
            let result = h.to_string();
            #[cfg(not(hand_only))]
            let result = {
                let p = pruv::$call($($arg),*);
                format!("{h}|{p}")
            };
            result
        }};
    }
    let result = match kind {
        "note_max" => both!(note_max()),
        "retry_later_ms" => both!(retry_later_ms()),
        "trace_steps" => both!(trace_steps()),
        "manual_cause" => both!(manual_cause()),
        "run_cause" => {
            let has_cause = flag(&mut words);
            let cause = number(&mut words);
            both!(run_cause(has_cause, cause))
        }
        "cut_units" => {
            let text = decode(words.next().unwrap());
            let max_units = number(&mut words);
            both!(cut_units(&text, max_units))
        }
        "note_cut" => {
            let note = decode(words.next().unwrap());
            both!(note_cut(&note))
        }
        "pump_gate" => {
            let closed = flag(&mut words);
            let closing = flag(&mut words);
            let running = flag(&mut words);
            both!(pump_gate(closed, closing, running))
        }
        "pump_hold" => {
            let commit_ok = flag(&mut words);
            let waiting = flag(&mut words);
            both!(pump_hold(commit_ok, waiting))
        }
        "pump_ready" => {
            let has_settings = flag(&mut words);
            let has_task = flag(&mut words);
            both!(pump_ready(has_settings, has_task))
        }
        "pump_head" => {
            let has_head = flag(&mut words);
            let claimed = flag(&mut words);
            let head_state = number(&mut words);
            let manual = flag(&mut words);
            let has_next_at = flag(&mut words);
            let next_at_ms = number(&mut words);
            let now_ms = number(&mut words);
            let blocked = flag(&mut words);
            both!(pump_head(has_head, claimed, head_state, manual, has_next_at, next_at_ms, now_ms, blocked))
        }
        "arm_plan" => {
            let closed = flag(&mut words);
            let at_ms = number(&mut words);
            let now_ms = number(&mut words);
            both!(arm_plan(closed, at_ms, now_ms))
        }
        "launch_ready" => {
            let has_settings = flag(&mut words);
            let has_task = flag(&mut words);
            both!(launch_ready(has_settings, has_task))
        }
        "launch_head" => {
            let aborted = flag(&mut words);
            let closing = flag(&mut words);
            let has_session = flag(&mut words);
            let has_deliver_fn = flag(&mut words);
            both!(launch_head(aborted, closing, has_session, has_deliver_fn))
        }
        "launch_tail" => {
            let delivered = flag(&mut words);
            let aborted = flag(&mut words);
            let closing = flag(&mut words);
            let scheduled = flag(&mut words);
            both!(launch_tail(delivered, aborted, closing, scheduled))
        }
        "launch_keep" => {
            let has_outcome = flag(&mut words);
            let closed = flag(&mut words);
            let gen_now = number(&mut words);
            let gen_start = number(&mut words);
            let outcome_aborted = flag(&mut words);
            both!(launch_keep(has_outcome, closed, gen_now, gen_start, outcome_aborted))
        }
        "run_result" => {
            let timed_out = flag(&mut words);
            let res = number(&mut words);
            both!(run_result(timed_out, res))
        }
        "crash_keep" => {
            let closed = flag(&mut words);
            let gen_now = number(&mut words);
            let gen_start = number(&mut words);
            both!(crash_keep(closed, gen_now, gen_start))
        }
        "crash_attempts" => {
            let attempts = number(&mut words);
            both!(crash_attempts(attempts))
        }
        "finally_plan" => {
            let has_woken = flag(&mut words);
            let woken = number(&mut words);
            let gen_now = number(&mut words);
            let gen_start = number(&mut words);
            let enabled = flag(&mut words);
            both!(finally_plan(has_woken, woken, gen_now, gen_start, enabled))
        }
        "settle_exhausted" => {
            let res = number(&mut words);
            let attempts = number(&mut words);
            let retry_max = number(&mut words);
            let deliver_failed = flag(&mut words);
            both!(settle_exhausted(res, attempts, retry_max, deliver_failed))
        }
        "settle_kind" => {
            let res = number(&mut words);
            let attempts = number(&mut words);
            let retry_max = number(&mut words);
            let deliver_failed = flag(&mut words);
            both!(settle_kind(res, attempts, retry_max, deliver_failed))
        }
        "settle_state" => {
            let kind = number(&mut words);
            both!(settle_state(kind))
        }
        "retry_after_ms" => {
            let delay_s = number(&mut words);
            let next_attempts = number(&mut words);
            both!(retry_after_ms(delay_s, next_attempts))
        }
        "first_differs" => {
            let first = decode(words.next().unwrap());
            let shot = decode(words.next().unwrap());
            both!(first_differs(&first, &shot))
        }
        "failed_step_n" => {
            let has_recent_last = flag(&mut words);
            let recent_n = number(&mut words);
            let steps_len = number(&mut words);
            both!(failed_step_n(has_recent_last, recent_n, steps_len))
        }
        "judge_mask" => {
            let exhausted = flag(&mut words);
            let has_url = flag(&mut words);
            let has_read = flag(&mut words);
            let has_read_text = flag(&mut words);
            let first_diff = flag(&mut words);
            let has_shot = flag(&mut words);
            let failed_last = flag(&mut words);
            let has_note = flag(&mut words);
            both!(judge_mask(exhausted, has_url, has_read, has_read_text, first_diff, has_shot, failed_last, has_note))
        }
        "trace_plan" => {
            let res = number(&mut words);
            let last_failed = flag(&mut words);
            let crashed = flag(&mut words);
            let has_note = flag(&mut words);
            let first_diff = flag(&mut words);
            let has_shot = flag(&mut words);
            both!(trace_plan(res, last_failed, crashed, has_note, first_diff, has_shot))
        }
        "trace_start" => {
            let has_recent = flag(&mut words);
            let steps_len = number(&mut words);
            both!(trace_start(has_recent, steps_len))
        }
        "trace_n" => {
            let has_recent = flag(&mut words);
            let recent_n = number(&mut words);
            let index = number(&mut words);
            both!(trace_n(has_recent, recent_n, index))
        }
        "commit_plan" => {
            let has_work = flag(&mut words);
            let has_event = flag(&mut words);
            let saved_state = number(&mut words);
            let saved_has_result = flag(&mut words);
            let has_closed_cb = flag(&mut words);
            let has_judge = flag(&mut words);
            let closed = flag(&mut words);
            let finish = flag(&mut words);
            both!(commit_plan(has_work, has_event, saved_state, saved_has_result, has_closed_cb, has_judge, closed, finish))
        }
        "commit_report" => {
            let reported = flag(&mut words);
            both!(commit_report(reported))
        }
        "close_unsaved_plan" => {
            let has_work = flag(&mut words);
            let has_event = flag(&mut words);
            let event_state = number(&mut words);
            let state_mask = number(&mut words);
            let closed = flag(&mut words);
            both!(close_unsaved_plan(has_work, has_event, event_state, state_mask, closed))
        }
        "stop_plan" => {
            let has_slot = flag(&mut words);
            let closed = flag(&mut words);
            both!(stop_plan(has_slot, closed))
        }
        "gen_bump" => {
            let epoch = number(&mut words);
            both!(gen_bump(epoch))
        }
        "come_back_verdict" => {
            let has_head = flag(&mut words);
            let head_id = decode(words.next().unwrap());
            let has_waiting = flag(&mut words);
            let waiting_id = decode(words.next().unwrap());
            let actor_person = flag(&mut words);
            both!(come_back_verdict(has_head, &head_id, has_waiting, &waiting_id, actor_person))
        }
        "fold_pump" => {
            let n = number(&mut words);
            let seed = number(&mut words);
            both!(fold_pump(n, seed))
        }
        "fold_settle" => {
            let n = number(&mut words);
            let seed = number(&mut words);
            both!(fold_settle(n, seed))
        }
        "fold_both" => {
            let n = number(&mut words);
            let seed = number(&mut words);
            both!(fold_both(n, seed))
        }
        "fold_sequence" => {
            let n = number(&mut words);
            let seed = number(&mut words);
            both!(fold_sequence(n, seed))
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

fn measure<T>(reps: usize, mut f: impl FnMut() -> T) -> (u128, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..reps {
        black_box(f());
    }
    (start.elapsed().as_nanos(), ALLOCS.load(Ordering::Relaxed) - before)
}

#[cfg(not(hand_only))]
fn perf(cell: &str, rounds: usize, reps: usize) {
    assert!(rounds > 0 && reps > 0);
    // Keep the large folds to one call per sample and use batches for tiny decisions.
    let batches = match cell {
        "fold_both_M" | "fold_sequence_L" => 1,
        "pump_head_tiny" | "settle_kind_tiny" => reps * 100,
        _ => panic!("bad perf cell {cell}"),
    };

    macro_rules! sample {
        ($lane:ident, $measure:ident, $round:expr) => {
            match cell {
                "fold_both_M" => $measure(batches, || {
                    let (n, seed) = black_box((100_000, 7 + $round as i64));
                    $lane::fold_both(n, seed)
                }),
                "fold_sequence_L" => $measure(batches, || {
                    let (n, seed) = black_box((500_000, 11 + $round as i64));
                    $lane::fold_sequence(n, seed)
                }),
                "pump_head_tiny" => $measure(batches, || {
                    let (has, claimed, state, manual, next, at, now, blocked) =
                        black_box((true, false, 0, false, true, 100, 100, false));
                    $lane::pump_head(has, claimed, state, manual, next, at, now, blocked)
                }),
                "settle_kind_tiny" => $measure(batches, || {
                    let (result, attempts, max, deliver_failed) = black_box((4, 2, 3, false));
                    $lane::settle_kind(result, attempts, max, deliver_failed)
                }),
                _ => unreachable!(),
            }
        };
    }
    fn evaluate<T>(_batches: usize, mut f: impl FnMut() -> T) -> T { f() }

    for round in 0..rounds {
        assert_eq!(sample!(hand, evaluate, round), sample!(pruv, evaluate, round));
        let samples = if round % 2 == 0 {
            [("hand", sample!(hand, measure, round)), ("pruv", sample!(pruv, measure, round))]
        } else {
            [("pruv", sample!(pruv, measure, round)), ("hand", sample!(hand, measure, round))]
        };
        for (lane, (ns, allocs)) in samples {
            println!("{cell} {lane} {} {}", ns as f64 / batches as f64, allocs as f64 / batches as f64);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => cases(),
        #[cfg(not(hand_only))]
        Some("perf") => perf(&args[2], args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("usage: cases | perf <cell> <rounds> <reps>"),
    }
}
