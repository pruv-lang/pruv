#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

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

fn state_code(state: &str) -> i64 {
    match state {
        "pending" => 1,
        "waiting" => 2,
        "closed" => 3,
        _ => 0,
    }
}

struct Verdicts {
    claim: fn(bool, i64) -> i64,
    insert: fn(bool) -> bool,
    close: fn(i64) -> bool,
    close_trim: fn(i64) -> bool,
    update_trim: fn(i64) -> bool,
    plan: fn(bool, bool, i64) -> i64,
    used: fn(bool, i64) -> i64,
    answer: fn(bool, i64) -> i64,
}

macro_rules! verdicts {
    ($lane:ident) => {
        Verdicts {
            claim: $lane::claim_state,
            insert: $lane::insert_event_allowed,
            close: $lane::close_events_guard,
            close_trim: $lane::close_trim_needed,
            update_trim: $lane::update_trim_needed,
            plan: $lane::ai_accept_plan,
            used: $lane::ai_used_count,
            answer: $lane::answer_verdict,
        }
    };
}

fn case(v: &Verdicts, line: &str) -> String {
    let w: Vec<_> = line.split_whitespace().collect();
    match w[0] {
        "C" => {
            let fresh = w[1] == "0";
            let saved = if fresh {
                0
            } else {
                match unhex(w[2]).as_str() {
                    "done" => 1,
                    "failed" => 2,
                    "unknown" => 3,
                    _ => 0,
                }
            };
            let state = match (v.claim)(fresh, saved) {
                0 => "pending",
                1 => "done",
                2 => "failed",
                3 => "unknown",
                code => return format!("invalid claim code {code}"),
            };
            format!("{}|{state}", u8::from(fresh))
        }
        "I" => {
            let own: Vec<_> = words(w[1]).map(|token| {
                if token == "~" { None } else { Some(unhex(token)) }
            }).collect();
            let open = own.iter().any(|s| matches!(s.as_deref(), Some("pending" | "waiting")));
            let insert = (v.insert)(open);
            format!("{}|{}", u8::from(insert), own.len() + usize::from(insert))
        }
        "U" => u8::from((v.update_trim)(state_code(w[1]))).to_string(),
        "K" => {
            let closing: Vec<_> = words(w[1]).collect();
            let mut existing: Vec<_> = words(w[2]).collect();
            let mut closed = 0;
            let mut trim = false;
            if (v.close)(closing.len() as i64) {
                for state in &mut existing {
                    if closing.contains(state) {
                        *state = "closed";
                        closed += 1;
                    }
                }
                trim = (v.close_trim)(closed);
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
            let mut rows: BTreeMap<&str, i64> = words(w[rows_index])
                .map(|row| {
                    let (key, count) = row.split_once(':').unwrap();
                    (key, count.parse().unwrap())
                })
                .collect();
            let count = rows.get(day).copied();
            if !accept {
                return (v.used)(count.is_some(), count.unwrap_or(0)).to_string();
            }
            let plan = (v.plan)(w[1] == "0", count.is_some(), count.unwrap_or(0));
            let write = plan != -1;
            if write {
                rows.retain(|key, _| *key >= day);
                rows.insert(day, plan);
            }
            let saved: Vec<_> = rows.iter().map(|(key, count)| format!("{key}:{count}")).collect();
            format!("{}|{}", u8::from(write), saved.join(","))
        }
        "X" => {
            let has_event = w[1] == "1";
            let original = if w[1] == "0" { "-" } else { w[2] };
            let code = if has_event { state_code(w[2]) } else { 0 };
            match (v.answer)(has_event, code) {
                0 => format!("none|{original}"),
                1 => "resumed|pending".into(),
                code => format!("invalid answer code {code}"),
            }
        }
        _ => panic!("bad case {line}"),
    }
}

struct Sample {
    flags: u64,
    code: i64,
    count: i64,
    states: i64,
    closed: i64,
}

fn samples() -> Vec<Sample> {
    let mut seed = 0x9E3779B97F4A7C15u64;
    (0..100_000)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            Sample {
                flags: seed,
                code: ((seed >> 4) % 4) as i64,
                count: ((seed >> 8) % 1_000_000_000_000) as i64,
                states: ((seed >> 12) % 5) as i64,
                closed: ((seed >> 16) % 5) as i64,
            }
        })
        .collect()
}

macro_rules! fold_lane {
    ($lane:ident, $samples:expr, $cell:expr) => {{
        let verdict = |s: &Sample| {
            let s = black_box(s);
            let fresh = s.flags & 1 != 0;
            let present = s.flags & 2 != 0;
            match $cell {
                "claim" => $lane::claim_state(fresh, s.code) as u64,
                "plan" => $lane::ai_accept_plan(fresh, present, s.count) as u64,
                "M" => {
                    let outputs = [
                        $lane::claim_state(fresh, s.code),
                        i64::from($lane::insert_event_allowed(s.flags & 4 != 0)),
                        i64::from($lane::close_events_guard(s.states)),
                        i64::from($lane::close_trim_needed(s.closed)),
                        i64::from($lane::update_trim_needed(s.code)),
                        $lane::ai_accept_plan(fresh, present, s.count),
                        $lane::ai_used_count(present, s.count),
                        $lane::answer_verdict(s.flags & 8 != 0, s.code),
                    ];
                    outputs.into_iter().fold(0u64, |sum, value| {
                        sum.wrapping_mul(31).wrapping_add(value as u64)
                    })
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
    let checks = [black_box(hand()), black_box(pruv())];
    assert_eq!(checks[0], checks[1], "checksum mismatch for {cell}");
    for round in 0..rounds {
        for offset in 0..2 {
            let lane = (round + offset) % 2;
            let before = ALLOCS.load(Ordering::Relaxed);
            let start = Instant::now();
            let check = black_box(lanes[lane]());
            let elapsed = start.elapsed().as_nanos();
            allocs[lane] += ALLOCS.load(Ordering::Relaxed) - before;
            assert_eq!(check, checks[lane]);
            times[lane].push(elapsed);
        }
    }
    for (lane, name) in ["hand", "pruv"].into_iter().enumerate() {
        times[lane].sort_unstable();
        let median = times[lane][rounds / 2];
        let allocations = allocs[lane] as f64 / rounds as f64;
        let check = checks[lane];
        println!(r#"{{"lane":"{name}","n":"{cell}","median_ns":{median},"allocs_per_round":{allocations},"check":{check}}}"#);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let hand = verdicts!(hand);
            let pruv = verdicts!(sol);
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                println!("{}\t{}", case(&hand, line), case(&pruv, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <claim|plan|M>"),
    }
}
