// LMAP-OM harness. The runner fills the paths to the compiled and hand modules.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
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
            ["A", id, removed, found, matches, blocked, state, blocks, pinned] =>
                $m::resolve_account_verdict(bit(id), bit(removed), bit(found), bit(matches),
                    bit(blocked), code(state), bit(blocks), bit(pinned)),
            _ => panic!("invalid case row {:?}", $words),
        }
    }};
}

type Account = (bool, bool, bool, bool, bool, i64, bool, bool);

fn account_states() -> Vec<Account> {
    // xorshift32 with the judge's default seed and column order.
    let mut state = 1u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    (0..100_000).map(|_| {
        (next() % 2 != 0, next() % 2 != 0, next() % 2 != 0, next() % 2 != 0,
            next() % 2 != 0, i64::from(next() % 3), next() % 2 != 0, next() % 2 != 0)
    }).collect()
}

macro_rules! resolve {
    ($m:ident, $account:expr) => {{
        let (id, removed, found, matches, blocked, state, blocks, pinned) = $account;
        $m::resolve_account_verdict(id, removed, found, matches, blocked, state, blocks, pinned) as u64
    }};
}

fn time_pair(rounds: usize, cell: &str, lanes: [&dyn Fn() -> u64; 2]) {
    assert!(rounds > 0);
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut allocs = [0, 0];
    let checks = lanes.map(|lane| black_box(lane()));
    assert_eq!(checks[0], checks[1], "cell {cell} warmup sums");
    for round in 0..rounds {
        for offset in 0..2 {
            let lane = (round + offset) % 2;
            let before = ALLOCS.load(Ordering::Relaxed);
            let start = Instant::now();
            let sum = black_box(lanes[lane]());
            let elapsed = start.elapsed().as_nanos();
            allocs[lane] += ALLOCS.load(Ordering::Relaxed) - before;
            times[lane].push(elapsed);
            assert_eq!(sum, checks[lane], "cell {cell} round {round} sum");
        }
    }
    for (i, name) in ["workerlimit_hand", "workerlimit_pruv"].iter().enumerate() {
        times[i].sort_unstable();
        let median = times[i][rounds / 2];
        let allocs = allocs[i] / rounds as u64;
        let sum = checks[i];
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{median},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
    }
}

fn perf(rounds: usize, cell: &str) {
    match cell {
        "S" => {
            let account = (true, false, true, true, false, 0, false, true);
            time_pair(rounds, cell, [
                &|| (0..100_000).map(|_| resolve!(hand, black_box(account))).sum(),
                &|| (0..100_000).map(|_| resolve!(sol, black_box(account))).sum(),
            ]);
        }
        "M" => {
            let accounts = account_states();
            time_pair(rounds, cell, [
                &|| accounts.iter().map(|&account| resolve!(hand, black_box(account))).sum(),
                &|| accounts.iter().map(|&account| resolve!(sol, black_box(account))).sum(),
            ]);
        }
        "L" => {
            let reason = (2, 2, 0, false, false, true);
            macro_rules! one_reason {
                ($m:ident) => {{
                    let (engine, error, failure, cause, usage, overload) = black_box(reason);
                    $m::worker_limit_reason(engine, error, failure, cause, usage, overload) as u64
                }};
            }
            time_pair(rounds, cell, [
                &|| (0..100_000).map(|_| one_reason!(hand)).sum(),
                &|| (0..100_000).map(|_| one_reason!(sol)).sum(),
            ]);
        }
        _ => panic!("invalid perf cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, file] if mode == "cases" => {
            for line in std::fs::read_to_string(file).unwrap().lines() {
                let words: Vec<_> = line.split_whitespace().collect();
                let hand = verdict!(hand, words.as_slice());
                let pruv = verdict!(sol, words.as_slice());
                println!("{hand}\t{pruv}");
            }
        }
        [mode, rounds, cell] if mode == "perf" => perf(rounds.parse().unwrap(), cell),
        _ => panic!("usage: cases <file> | perf <rounds> <S|M|L>"),
    }
}
