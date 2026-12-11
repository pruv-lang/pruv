#![allow(dead_code)]
// The runner fills the paths to the compiled and hand modules.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use account_host::{Reply, Trace};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            let live = LIVE.fetch_add(layout.size() as u64, Ordering::Relaxed) + layout.size() as u64;
            PEAK.fetch_max(live, Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn bit(word: &str) -> bool {
    match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid boolean {word}"),
    }
}

fn code(word: &str) -> i64 {
    word.parse().unwrap()
}

fn balance(word: &str) -> &str {
    if word == "-" { "" } else { word }
}

macro_rules! verdict {
    ($m:ident, $words:expr) => {{
        match $words {
            ["R", engine, error, failure, cause, usage, overload] =>
                $m::worker_limit_reason(code(engine), code(error), code(failure),
                    bit(cause), bit(usage), bit(overload)),
            ["C", event, eh, eu, eb, ep, current, ch, cu, cb, cp] =>
                i64::from($m::credits_changed(bit(event), bit(eh), bit(eu), balance(eb), bit(ep),
                    bit(current), bit(ch), bit(cu), balance(cb), bit(cp))),
            ["E", state, status, reset, evidence] =>
                $m::limit_event_verdict(code(state), code(status), bit(reset), bit(evidence)),
            ["W", previous, state, engine, reason, windows] =>
                $m::worker_limit_state_verdict(bit(previous), code(state), code(engine),
                    code(reason), bit(windows)),
            _ => panic!("invalid case row {:?}", $words),
        }
    }};
}

fn unhex(value: &str) -> Option<String> {
    let value = value.strip_prefix('x')?;
    Some(String::from_utf8((0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect()).unwrap())
}

fn encode(value: Option<&str>) -> String {
    match value {
        None => "~".to_owned(),
        Some(value) => {
            use std::fmt::Write;
            let mut out = String::with_capacity(1 + value.len() * 2);
            out.push('x');
            for byte in value.bytes() { write!(out, "{byte:02x}").unwrap(); }
            out
        }
    }
}

#[derive(Default)]
struct Outcome {
    error: Option<String>,
    key: Option<&'static str>,
    name: Option<String>,
    engine: Option<String>,
    ko: Option<String>,
    en: Option<String>,
    account: Option<(String, String)>,
}

fn show(outcome: Outcome, trace: Trace) -> String {
    let (id, name) = outcome.account.as_ref()
        .map_or((None, None), |(id, name)| (Some(id.as_str()), Some(name.as_str())));
    let shape = if outcome.error.is_some() { "error" } else if id.is_some() { "picked" } else { "default" };
    let handle = (id.is_some() && !trace.calls.is_empty() && matches!(trace.reply, Reply::Handle)).then_some("handle");
    [
        Some(shape), outcome.error.as_deref(), outcome.key, outcome.name.as_deref(),
        outcome.engine.as_deref(), outcome.ko.as_deref(), outcome.en.as_deref(), id, name, handle,
    ].into_iter().chain(trace.calls.iter().flat_map(|(id, turn)| [Some(id.as_str()), turn.as_deref()]))
        .map(encode).collect::<Vec<_>>().join(",")
}

struct Input<R> {
    id: String,
    engine: String,
    label: String,
    removed: bool,
    use_credits: bool,
    default_credit_use: bool,
    default_without: bool,
    default_with: bool,
    readiness: Option<R>,
    main_account: String,
    turn: String,
    reply: Reply,
}

macro_rules! account_lane {
    ($lane:ident, $m:ident) => {
        mod $lane {
            use super::*;
            use $m::{AccountDecision, Detail, Readiness, Status};

            pub fn parse(words: &[&str]) -> Input<Readiness> {
                let ["A", id, engine, label, removed, use_credits, default_credit_use, default_without, default_with,
                    found, actual_engine, name, blocked, blocked_ko, blocked_en, status, info_ko, info_en,
                    credit_use, blocks_without, blocks_with, main_account, turn, reply] = words else {
                    panic!("invalid account row {words:?}");
                };
                let detail = |ko, en| unhex(ko).map(|ko| Detail { ko, en: unhex(en).unwrap() });
                let readiness = bit(found).then(|| Readiness {
                    engine: unhex(actual_engine).unwrap(), name: unhex(name).unwrap(),
                    blocked: bit(blocked), blocked_detail: detail(blocked_ko, blocked_en),
                    status: match *status {
                        "ready" => Status::Ready,
                        "login-required" => Status::LoginRequired,
                        "usage-limit" => Status::Limited,
                        "missing" => Status::Missing,
                        "unsupported-version" => Status::Unsupported,
                        "checking" => Status::Checking,
                        "unknown" => Status::Unknown,
                        _ => panic!("invalid status {status}"),
                    },
                    detail: detail(info_ko, info_en), credit_use: bit(credit_use),
                    blocks_without_credits: bit(blocks_without), blocks_with_credits: bit(blocks_with),
                });
                Input {
                    id: unhex(id).unwrap_or_default(), engine: unhex(engine).unwrap(), label: unhex(label).unwrap(),
                    removed: bit(removed), use_credits: bit(use_credits), default_credit_use: bit(default_credit_use),
                    default_without: bit(default_without), default_with: bit(default_with), readiness,
                    main_account: unhex(main_account).unwrap_or_default(), turn: unhex(turn).unwrap(),
                    reply: match *reply {
                        "0" => Reply::Handle, "1" => Reply::Absent,
                        "2" => Reply::Error, "3" => Reply::ThrownValue,
                        _ => panic!("invalid reply {reply}"),
                    },
                }
            }

            fn resolve(input: &Input<Readiness>) -> (AccountDecision, Trace) {
                account_host::begin(input.reply);
                let decision = $m::resolve_account_verdict(&input.id, &input.engine, &input.label, input.removed,
                    input.use_credits, input.default_credit_use, input.default_without, input.default_with,
                    &input.readiness, &input.main_account, &input.turn);
                (decision, account_host::finish())
            }

            pub fn account(words: &[&str]) -> String {
                let (decision, trace) = resolve(&parse(words));
                let mut outcome = Outcome::default();
                match decision {
                    AccountDecision::Default => {}
                    AccountDecision::Missing(name, engine) => {
                        outcome.error = Some(format!("No account {name} for {engine}. Use an account id from ai_targets."));
                        outcome.key = Some("wireWork.deleg.accountMissing");
                        outcome.name = Some(name);
                        outcome.engine = Some(engine);
                    }
                    AccountDecision::Unavailable(name, ko, en) => {
                        outcome.error = Some(format!("Account {name} cannot be used now ({en}). Do not switch to another account yourself; leave target.account out to use the representative delegation account, or tell the user."));
                        outcome.key = Some("wireWork.deleg.accountUnavailable");
                        outcome.name = Some(name);
                        outcome.ko = Some(ko);
                        outcome.en = Some(en);
                    }
                    AccountDecision::Picked(id, name) => outcome.account = Some((id, name)),
                    AccountDecision::RefError => outcome.error = Some(match trace.reply {
                        Reply::Error => "credential slot is gone",
                        Reply::ThrownValue => "account reference no longer exists",
                        _ => panic!("ref error without a scripted exception"),
                    }.to_owned()),
                }
                show(outcome, trace)
            }

            pub fn perf(input: &Input<Readiness>) -> usize {
                let (decision, trace) = resolve(black_box(input));
                black_box(trace);
                match decision {
                    AccountDecision::Default => 0,
                    AccountDecision::Missing(name, engine) => name.len() + engine.len(),
                    AccountDecision::Unavailable(name, ko, en) => name.len() + ko.len() + en.len(),
                    AccountDecision::Picked(id, name) => id.len() + name.len(),
                    AccountDecision::RefError => 1,
                }
            }
        }
    };
}

account_lane!(hand_lane, hand);
account_lane!(pruv_lane, sol);

fn measure(run: impl FnOnce() -> usize, count: usize) {
    let initial = LIVE.load(Ordering::Relaxed);
    PEAK.store(initial, Ordering::Relaxed);
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    let checksum = black_box(run());
    let elapsed = start.elapsed().as_nanos() as f64 / count as f64;
    let allocations = (ALLOCS.load(Ordering::Relaxed) - before) as f64 / count as f64;
    let heap = PEAK.load(Ordering::Relaxed) - initial;
    let rss = std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|status| status.lines().find_map(|line| {
            line.strip_prefix("VmHWM:")?
                .split_whitespace().next()?.parse::<u64>().ok()
        })).unwrap_or(0) * 1024;
    println!("{elapsed} {allocations} {heap} {rss} {checksum}");
}

fn perf(lane: &str, cell: &str, path: &str) {
    if cell == "L" {
        let evaluate = if lane == "hand" { hand::worker_limit_reason } else { sol::worker_limit_reason };
        measure(|| (0..100_000).map(|_| {
            let (engine, error, failure, cause, usage, overload) = black_box((2, 2, 0, false, false, true));
            evaluate(engine, error, failure, cause, usage, overload) as usize
        }).sum(), 100_000);
        return;
    }
    let cases = std::fs::read_to_string(path).unwrap();
    let mut rows: Vec<_> = cases.lines().filter(|line| line.starts_with("A "))
        .map(|line| line.split_whitespace().collect::<Vec<_>>()).collect();
    if cell == "S" {
        rows.retain(|row| row[15] == "ready" && row[23] == "0" && row[10] == row[2]
            && row[9] == "1" && row[12] == "0" && row[1] != "~" && row[1] == row[21]
            && row[19] == "0" && row[20] == "0");
        rows.truncate(1);
    }
    assert!(!rows.is_empty());
    let repeats = 100_000_usize.div_ceil(rows.len());
    let count = repeats * rows.len();
    macro_rules! timed {
        ($m:ident) => {
            let inputs: Vec<_> = rows.iter().map(|row| $m::parse(row)).collect();
            measure(|| (0..repeats).flat_map(|_| inputs.iter()).map($m::perf).sum(), count);
        }
    }
    if lane == "hand" { timed!(hand_lane); } else { timed!(pruv_lane); }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, file] if mode == "cases" => {
            for line in std::fs::read_to_string(file).unwrap().lines() {
                let words: Vec<_> = line.split_whitespace().collect();
                if words[0] == "A" {
                    println!("{}\t{}", hand_lane::account(&words), pruv_lane::account(&words));
                } else {
                    let hand = verdict!(hand, words.as_slice());
                    let pruv = verdict!(sol, words.as_slice());
                    println!("{hand}\t{pruv}");
                }
            }
        }
        [mode, lane, cell, file] if mode == "perf" => perf(lane, cell, file),
        _ => panic!("usage: cases <file> | perf <lane> <S|M|L> <file>"),
    }
}
