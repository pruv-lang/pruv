// Compiler correctness review of a proof-checked programming language (wrong results, missing tests, spec mismatch). No security work.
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

fn millis(word: &str) -> usize {
    word.parse().unwrap()
}

macro_rules! verdict {
    ($m:ident, $words:expr) => {
        match $words {
            ["op_mutates", op] => $m::op_mutates(code(op)) as u64,
            ["op_native", op] => $m::op_native(code(op)) as u64,
            ["op_mutating", op, expression] => $m::op_mutating(code(op), bit(expression)) as u64,
            ["op_ms", op, has_timeout, timeout] =>
                $m::op_ms(code(op), bit(has_timeout), millis(timeout)) as u64,
            ["timer_ms", op, expression, has_timeout, timeout] =>
                $m::timer_ms(code(op), bit(expression), bit(has_timeout), millis(timeout)) as u64,
            ["call_refusal", sender, aborted] => $m::call_refusal(bit(sender), bit(aborted)) as u64,
            ["cancel_sent", mutating, posted] => $m::cancel_sent(bit(mutating), bit(posted)) as u64,
            ["abort_action", mutating] => $m::abort_action(bit(mutating)) as u64,
            ["timeout_sent", mutating] => $m::timeout_sent(bit(mutating)) as u64,
            ["receive_accepts", result, call_id, ok] =>
                $m::receive_accepts(bit(result), bit(call_id), bit(ok)) as u64,
            ["receive_sent", kind] => $m::receive_sent(code(kind)) as u64,
            ["op_refusal", aborted, target, op, held] =>
                $m::op_refusal(bit(aborted), bit(target), code(op), bit(held)) as u64,
            _ => panic!("invalid case row {:?}", $words),
        }
    };
}

struct State {
    op: i64,
    expression: bool,
    has_timeout: bool,
    timeout: usize,
    aborted: bool,
    target: bool,
    held: bool,
}

fn seeded_states() -> Vec<State> {
    let mut state = 1u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    (0..100_000).map(|_| State {
        op: i64::from(next() % 17) - 1,
        expression: next() % 2 != 0,
        has_timeout: next() % 2 != 0,
        timeout: (next() % 1_000_000_001) as usize,
        aborted: next() % 2 != 0,
        target: next() % 2 != 0,
        held: next() % 2 != 0,
    }).collect()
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
    for (i, name) in ["taskopex_hand", "taskopex_pruv"].iter().enumerate() {
        times[i].sort_unstable();
        let median = times[i][rounds / 2];
        let allocs = allocs[i] / rounds as u64;
        let sum = checks[i];
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{median},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
    }
}

fn perf(rounds: usize, cell: &str) {
    const OPS: [i64; 17] = [-1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    match cell {
        "S" => {
            macro_rules! sum_timers {
                ($m:ident) => {
                    OPS.iter().copied().cycle().take(100_000).map(|op| {
                        let (op, expression, has_timeout, timeout) = black_box((op, true, true, 1000));
                        $m::timer_ms(op, expression, has_timeout, timeout) as u64
                    }).sum()
                };
            }
            time_pair(rounds, cell, [&|| sum_timers!(hand), &|| sum_timers!(sol)]);
        }
        "R" => {
            macro_rules! sum_refusals {
                ($m:ident) => {
                    OPS.iter().copied().cycle().take(100_000).map(|op| {
                        let (aborted, target, op, held) = black_box((false, false, op, true));
                        $m::op_refusal(aborted, target, op, held) as u64
                    }).sum()
                };
            }
            time_pair(rounds, cell, [&|| sum_refusals!(hand), &|| sum_refusals!(sol)]);
        }
        "M" => {
            let states = seeded_states();
            macro_rules! sum_mixed {
                ($m:ident) => {
                    states.iter().map(|state| {
                        let state = black_box(state);
                        $m::op_ms(state.op, state.has_timeout, state.timeout) as u64
                            + $m::timer_ms(state.op, state.expression, state.has_timeout, state.timeout) as u64
                            + $m::op_refusal(state.aborted, state.target, state.op, state.held) as u64
                    }).sum()
                };
            }
            time_pair(rounds, cell, [&|| sum_mixed!(hand), &|| sum_mixed!(sol)]);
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
        _ => panic!("usage: cases <file> | perf <rounds> <S|R|M>"),
    }
}
