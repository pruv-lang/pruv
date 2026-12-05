#![allow(dead_code, unexpected_cfgs)]

#[path = "@HAND@"] mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"] mod sol;
#[cfg(hand_only)]
use hand as sol;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn number(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.number() != 0 }

    fn text(&mut self) -> String {
        let hex = self.0.next().unwrap().strip_prefix('x').unwrap();
        let bytes = (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn ids(&mut self) -> Vec<String> {
        (0..self.number()).map(|_| self.text()).collect()
    }
}

fn show(values: &[i64]) -> String {
    if values.is_empty() { return "-".into(); }
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let result = match input.0.next().unwrap() {
            "H" => {
                let known = input.ids();
                let incoming = input.ids();
                let overflow = input.flag();
                show($lane::merge_holds(&known, &incoming, overflow).as_slice())
            }
            "P" => {
                let record_peers = input.ids();
                let slot_sessions = input.ids();
                let slot_overflow = input.flag();
                let record_overflow = input.flag();
                show($lane::merged_peers(&record_peers, &slot_sessions, slot_overflow, record_overflow).as_slice())
            }
            "A" => {
                let has_before = input.flag();
                let same_session = input.flag();
                let same_turn = input.flag();
                let stage_after = input.flag();
                let owner_request = input.flag();
                let broken = input.flag();
                let unconfirmed = input.flag();
                i64::from($lane::after_gate(has_before, same_session, same_turn, stage_after, owner_request, broken, unconfirmed)).to_string()
            }
            "B" => {
                let found = input.flag();
                let same_session = input.flag();
                let same_turn = input.flag();
                let stage_before = input.flag();
                let same_key = input.flag();
                i64::from($lane::before_gate(found, same_session, same_turn, stage_before, same_key)).to_string()
            }
            "U" => {
                let after_interleaved = input.flag();
                let after_has_peers = input.flag();
                let after_peers_overflow = input.flag();
                let slot_has_concurrent = input.flag();
                let slot_overflow = input.flag();
                let before_interleaved = input.flag();
                let before_has_peers = input.flag();
                let before_peers_overflow = input.flag();
                i64::from($lane::use_direct(after_interleaved, after_has_peers, after_peers_overflow, slot_has_concurrent, slot_overflow, before_interleaved, before_has_peers, before_peers_overflow)).to_string()
            }
            "C" => {
                let has_direct = input.flag();
                let direct_overflow = input.flag();
                let direct_any = input.flag();
                let after_interleaved = input.flag();
                let after_any_changes = input.flag();
                let after_changes_overflow = input.flag();
                let has_prev = input.flag();
                let prev_is_before = input.flag();
                let broken = input.flag();
                let unconfirmed = input.flag();
                $lane::changed_code(has_direct, direct_overflow, direct_any, after_interleaved, after_any_changes, after_changes_overflow, has_prev, prev_is_before, broken, unconfirmed).to_string()
            }
            "G" => {
                let has_direct = input.flag();
                let direct_overflow = input.flag();
                let has_prev = input.flag();
                let changes_overflow = input.flag();
                i64::from($lane::listing_gate(has_direct, direct_overflow, has_prev, changes_overflow)).to_string()
            }
            "W" => {
                let has_direct = input.flag();
                let prev_is_before = input.flag();
                i64::from($lane::walk_needed(has_direct, prev_is_before)).to_string()
            }
            "T" => {
                let step = input.number();
                let has_record = input.flag();
                let changes_overflow = input.flag();
                let owner_is_request = input.flag();
                let same_session = input.flag();
                let same_turn = input.flag();
                let stage_op = input.flag();
                let broken = input.flag();
                let unconfirmed = input.flag();
                let has_op_id = input.flag();
                $lane::walk_step(step, has_record, changes_overflow, owner_is_request, same_session, same_turn, stage_op, broken, unconfirmed, has_op_id).to_string()
            }
            "K" => {
                let status = input.text();
                let before_truncated = input.flag();
                let after_truncated = input.flag();
                let excluded_before = input.flag();
                let excluded_after = input.flag();
                $lane::change_kind(&status, before_truncated, after_truncated, excluded_before, excluded_after).to_string()
            }
            "E" => {
                let found = input.flag();
                let covered = input.flag();
                let kind = input.number();
                $lane::engine_merge(found, covered, kind).to_string()
            }
            "R" => {
                let hold_above_slot = input.flag();
                let slot_above_hold = input.flag();
                i64::from($lane::unrelated(hold_above_slot, slot_above_hold)).to_string()
            }
            "S" => {
                let peers = input.ids();
                let hold_sessions = input.ids();
                let any_unrelated = input.flag();
                i64::from($lane::beside(any_unrelated, &peers, &hold_sessions)).to_string()
            }
            "F" => {
                let source = input.number();
                let rel_below = input.flag();
                let in_reported = input.flag();
                let beside_or_overflow = input.flag();
                let foreign = input.flag();
                $lane::file_flags(source, rel_below, in_reported, beside_or_overflow, foreign).to_string()
            }
            "L" => {
                let total = input.number();
                show($lane::listed_counts(total).as_slice())
            }
            "X" => {
                let first = $lane::engine_merge(false, false, 1);
                let second = $lane::engine_merge(first > 0, false, 2);
                let flags = $lane::file_flags(3, false, true, false, false);
                let counts = $lane::listed_counts(1);
                i64::from(first == 1 && second == 0 && flags == 1 && counts.as_slice() == [1, 0]).to_string()
            }
            op => panic!("unknown operation: {op}"),
        };
        assert!(input.0.next().is_none());
        result
    }};
}

macro_rules! workload {
    ($lane:ident, $cell:expr, $known:expr, $incoming:expr) => {{
        let mut check = 0;
        match $cell {
            "walk_step" => {
                for i in 0..1_000_000 {
                    check += black_box($lane::walk_step(black_box(i % 23), true, false,
                        black_box(i % 2 == 0), true, true, true, false, false, true));
                }
            }
            "change_kind" => {
                let statuses = ["A100", "D", "M", "T", "R", ""];
                for i in 0..1_000_000 {
                    check += black_box($lane::change_kind(black_box(statuses[i % statuses.len()]),
                        false, false, false, false));
                }
            }
            "merge_holds" => {
                for i in 0..10_000 {
                    let result = black_box($lane::merge_holds(black_box($known), black_box($incoming),
                        black_box(i % 2 == 0)));
                    check += result.as_slice().iter().sum::<i64>();
                }
            }
            _ => unreachable!(),
        }
        check
    }};
}

fn perf(rounds: usize, cell: &str) {
    let known: Vec<_> = (0..50).map(|i| format!("id-{i}")).collect();
    let incoming = known.clone();
    let jobs: &[&str] = match cell {
        "M" => &["walk_step", "change_kind"],
        "L" => &["merge_holds"],
        _ => panic!("unknown cell: {cell}"),
    };
    for &job in jobs {
        let mut samples = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
        let mut allocations = [0, 0];
        let mut checks = [0, 0];
        for round in 0..rounds {
            for lane in [round % 2, 1 - round % 2] {
                let before = ALLOCS.load(Relaxed);
                let start = Instant::now();
                let check = if lane == 0 {
                    workload!(hand, job, &known, &incoming)
                } else {
                    workload!(sol, job, &known, &incoming)
                };
                let elapsed = start.elapsed().as_nanos();
                allocations[lane] += ALLOCS.load(Relaxed) - before;
                samples[lane].push(elapsed);
                checks[lane] += check;
            }
        }
        assert_eq!(checks[0], checks[1]);
        for (lane, name) in ["hand", "pruv"].iter().enumerate() {
            samples[lane].sort_unstable();
            println!("{{\"lane\":\"{}\",\"cell\":\"{cell}\",\"job\":\"{job}\",\"median_ns\":{},\"allocs_per_round\":{},\"check\":{}}}",
                name, samples[lane][rounds / 2], allocations[lane] / rounds as u64, checks[lane]);
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        mode => panic!("unknown mode: {mode}"),
    }
}

