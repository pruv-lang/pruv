#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn words(token: &str) -> impl Iterator<Item = &str> {
    token.split(',').filter(move |_| token != "-")
}

fn unhex(token: &str) -> String {
    if matches!(token, "-" | "_") {
        return String::new();
    }
    let bytes = (0..token.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

// One body for both lanes: each lane has its own enums, so the text printed here is lane-neutral.
macro_rules! lane_case {
    ($name:ident, $lane:ident) => {
        fn $name(line: &str) -> String {
            let w: Vec<_> = line.split_whitespace().collect();
            match w[0] {
                "C" => {
                    let fresh = w[1] == "0";
                    let saved = if fresh { String::new() } else { unhex(w[2]) };
                    let state = match $lane::claim_state(fresh, &saved) {
                        $lane::ClaimState::Pending => "pending",
                        $lane::ClaimState::Done => "done",
                        $lane::ClaimState::Failed => "failed",
                        $lane::ClaimState::Unknown => "unknown",
                    };
                    format!("{}|{state}", u8::from(fresh))
                }
                "I" => {
                    let own: Vec<_> = words(w[1]).map(|token| {
                        if token == "~" { None } else { Some(unhex(token)) }
                    }).collect();
                    let open = own.iter().any(|s| {
                        let state = match s {
                            Some(text) => $lane::event_state(text),
                            None => $lane::EventState::Other,
                        };
                        matches!(state, $lane::EventState::Pending | $lane::EventState::Waiting)
                    });
                    let insert = $lane::insert_event_allowed(open);
                    format!("{}|{}", u8::from(insert), own.len() + usize::from(insert))
                }
                "U" => u8::from($lane::update_trim_needed($lane::event_state(w[1]))).to_string(),
                "K" => {
                    let closing: Vec<_> = words(w[1]).collect();
                    let mut existing: Vec<_> = words(w[2]).collect();
                    let mut closed = 0;
                    let mut trim = false;
                    if $lane::close_events_guard(closing.len()) {
                        for state in &mut existing {
                            if closing.contains(state) {
                                *state = "closed";
                                closed += 1;
                            }
                        }
                        trim = $lane::close_trim_needed(closed);
                    }
                    existing.sort_unstable();
                    format!("{closed}|{}|{}", u8::from(trim), existing.join(","))
                }
                "A" | "V" => {
                    let accept = w[0] == "A";
                    let rows_index = if accept { 2 } else { 1 };
                    let day = match w[rows_index + 1] {
                        "-" => "",
                        day => day,
                    };
                    let mut rows: BTreeMap<&str, u64> = words(w[rows_index])
                        .map(|row| {
                            let (key, count) = row.split_once(':').unwrap();
                            (key, count.parse().unwrap())
                        })
                        .collect();
                    let count = rows.get(day).copied();
                    if !accept {
                        return $lane::ai_used_count(count).to_string();
                    }
                    let plan = $lane::ai_accept_plan(w[1] == "0", count);
                    if let Some(next) = plan {
                        rows.retain(|key, _| *key >= day);
                        rows.insert(day, next);
                    }
                    let saved: Vec<_> = rows.iter().map(|(key, count)| format!("{key}:{count}")).collect();
                    format!("{}|{}", u8::from(plan.is_some()), saved.join(","))
                }
                "X" => {
                    let original = if w[1] == "0" { "-" } else { w[2] };
                    let event = (w[1] == "1").then(|| $lane::event_state(w[2]));
                    if $lane::answer_verdict(event) {
                        "resumed|pending".into()
                    } else {
                        format!("none|{original}")
                    }
                }
                _ => panic!("bad case {line}"),
            }
        }
    };
}

lane_case!(hand_case, hand);
lane_case!(pruv_case, sol);

struct Sample {
    flags: u64,
    saved: &'static str,
    state: &'static str,
    count: u64,
    states: usize,
    closed: usize,
}

fn samples() -> Vec<Sample> {
    let mut seed = 0x9E3779B97F4A7C15u64;
    (0..100_000)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let code = ((seed >> 4) % 4) as usize;
            Sample {
                flags: seed,
                saved: ["pending", "done", "failed", "unknown"][code],
                state: ["other", "pending", "waiting", "closed"][code],
                count: (seed >> 8) % 1_000_000_000_000,
                states: ((seed >> 12) % 5) as usize,
                closed: ((seed >> 16) % 5) as usize,
            }
        })
        .collect()
}

macro_rules! fold_lane {
    ($lane:ident, $samples:expr, $cell:expr) => {{
        let claim = |fresh: bool, saved: &str| match $lane::claim_state(fresh, saved) {
            $lane::ClaimState::Pending => 0u64,
            $lane::ClaimState::Done => 1,
            $lane::ClaimState::Failed => 2,
            $lane::ClaimState::Unknown => 3,
        };
        let plan = |fresh: bool, count: Option<u64>| match $lane::ai_accept_plan(fresh, count) {
            Some(next) => next,
            None => u64::MAX,
        };
        let verdict = |s: &Sample| {
            let s = black_box(s);
            let fresh = s.flags & 1 != 0;
            let count = (s.flags & 2 != 0).then_some(s.count);
            match $cell {
                "claim" => claim(fresh, s.saved),
                "plan" => plan(fresh, count),
                "M" => {
                    let event = (s.flags & 8 != 0).then(|| $lane::event_state(s.state));
                    let outputs = [
                        claim(fresh, s.saved),
                        u64::from($lane::insert_event_allowed(s.flags & 4 != 0)),
                        u64::from($lane::close_events_guard(s.states)),
                        u64::from($lane::close_trim_needed(s.closed)),
                        u64::from($lane::update_trim_needed($lane::event_state(s.state))),
                        plan(fresh, count),
                        $lane::ai_used_count(count),
                        u64::from($lane::answer_verdict(event)),
                    ];
                    outputs.into_iter().fold(0u64, |sum, value| sum.wrapping_mul(31).wrapping_add(value))
                }
                _ => panic!("unknown cell"),
            }
        };
        $samples.iter().map(verdict).fold(0u64, u64::wrapping_add)
    }};
}

fn perf(rounds: usize, cell: &str) {
    assert!(rounds > 0);
    let samples = samples();
    let hand = || fold_lane!(hand, samples, cell);
    let pruv = || fold_lane!(sol, samples, cell);
    let lanes: [&dyn Fn() -> u64; 2] = [&hand, &pruv];
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut allocs = [0; 2];
    let mut peaks = [0; 2];
    let checks = [black_box(hand()), black_box(pruv())];
    assert_eq!(checks[0], checks[1], "checksum mismatch for {cell}");
    for round in 0..rounds {
        for offset in 0..2 {
            let lane = (round + offset) % 2;
            let baseline = LIVE.load(Relaxed);
            PEAK.store(baseline, Relaxed);
            let before = ALLOCS.load(Relaxed);
            let start = Instant::now();
            let check = black_box(lanes[lane]());
            let elapsed = start.elapsed().as_nanos();
            allocs[lane] += ALLOCS.load(Relaxed) - before;
            peaks[lane] = peaks[lane].max(PEAK.load(Relaxed) - baseline);
            assert_eq!(check, checks[lane]);
            times[lane].push(elapsed);
        }
    }
    for (lane, name) in ["hand", "pruv"].into_iter().enumerate() {
        times[lane].sort_unstable();
        let median = times[lane][rounds / 2];
        let allocations = allocs[lane] as f64 / rounds as f64;
        let check = checks[lane];
        let peak = peaks[lane];
        println!(r#"{{"lane":"{name}","n":"{cell}","median_ns":{median},"allocs_per_round":{allocations},"peak_bytes":{peak},"check":{check}}}"#);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                println!("{}\t{}", hand_case(line), pruv_case(line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <claim|plan|M>"),
    }
}
