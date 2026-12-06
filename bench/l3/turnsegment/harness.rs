use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

macro_rules! observe {
    () => {
        pub fn snapshot(state: &Segs) -> String {
            let mut rows = Vec::new();
            for (i, turn) in state.turns.iter().enumerate() {
                rows.push(format!(
                    "{},{},{},{},{},{},{},{}",
                    &state.sessions[i], turn, state.started[i], state.delegations[i],
                    state.ended[i], state.noticed[i], state.timers[i], state.generations[i]
                ));
            }
            rows.join(";")
        }
    };
}

mod hand {
    include!("hand/turnsegment.rs");
    observe!();
}

#[path = "solution.rs"]
mod pruv;

static ALLOCS: AtomicU64 = AtomicU64::new(0);

struct Allocator;

unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Allocator = Allocator;

enum Op<'a> {
    Begin(&'a str, &'a str, i64),
    Fire(&'a str, i64),
    Over(&'a str, i64),
    Counted(&'a str),
    Refused(&'a str),
    Release(&'a str),
    Take(&'a str),
    Forget(&'a str),
    Dispose,
}

fn ops(wire: &str) -> Vec<Op<'_>> {
    wire.split(';').map(|row| {
        let mut fields = row.split_ascii_whitespace();
        let code = fields.next().unwrap();
        let mut next = || fields.next().unwrap();
        match code {
            "B" => Op::Begin(next(), next(), next().parse().unwrap()),
            "F" => Op::Fire(next(), next().parse().unwrap()),
            "O" => Op::Over(next(), next().parse().unwrap()),
            "C" => Op::Counted(next()),
            "R" => Op::Refused(next()),
            "L" => Op::Release(next()),
            "T" => Op::Take(next()),
            "G" => Op::Forget(next()),
            "D" => Op::Dispose,
            _ => panic!("invalid state op {code}"),
        }
    }).collect()
}

fn joined(numbers: impl IntoIterator<Item = i64>) -> String {
    numbers.into_iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",")
}

macro_rules! lane {
    ($module:ident, $case:ident, $perf:ident, $step:ident) => {
        fn $step(s: $module::Segs, op: &Op<'_>) -> $module::Segs {
            match *op {
                Op::Begin(session, turn, at) => $module::begin(s, session, turn, at),
                Op::Fire(turn, generation) => $module::timer_fire(s, turn, generation),
                Op::Over(turn, at) => $module::over(s, turn, at),
                Op::Counted(turn) => $module::counted(s, turn),
                Op::Refused(turn) => $module::refused(s, turn),
                Op::Release(turn) => $module::release(s, turn),
                Op::Take(turn) => $module::take(s, turn),
                Op::Forget(session) => $module::forget(s, session),
                Op::Dispose => $module::dispose(s),
            }
        }

        fn $case(wire: &str) -> String {
            match wire.as_bytes()[0] {
                b'N' | b'K' | b'S' => {
                    let mut words = wire.split_ascii_whitespace().skip(1);
                    let mut number = || words.next().unwrap().parse::<i64>().unwrap();
                    let code = match wire.as_bytes()[0] {
                        b'N' => {
                            let (exists, closing, target, matches, engine, steers) =
                                (number(), number(), number(), number(), number(), number());
                            i64::from($module::notice_ok(
                                exists != 0 && closing == 0 && target != 0,
                                matches != 0,
                                engine == 1,
                                usize::try_from(steers).unwrap(),
                            ))
                        }
                        b'K' => {
                            let [ended, busy, completed, has_execution, plan, copied, imported,
                                temporary, run_as, unavailable, last_turn, request_scoped,
                                engine_same, mode_same, has_budget, budget_found, budget_open,
                                budget_stopped, waiting] = std::array::from_fn(|_| number() != 0);
                            $module::continue_code(
                                ended, busy, completed, has_execution, plan, copied, imported,
                                temporary, run_as, unavailable, last_turn, request_scoped,
                                engine_same, mode_same, has_budget, budget_found, budget_open,
                                budget_stopped, waiting,
                            )
                        }
                        _ => {
                            let [ko, budget, sent_from, request_scoped, effort, account, mode,
                                no_parent_report] = std::array::from_fn(|_| number() != 0);
                            $module::spec_codes(
                                ko, budget, sent_from, request_scoped, effort, account, mode,
                                no_parent_report,
                            )
                        }
                    };
                    return code.to_string();
                }
                _ => {}
            }
            let mut state = $module::segs_new();
            let mut codes = Vec::new();
            for op in ops(wire) {
                state = $step(state, &op);
                codes.push($module::seg_code(&state));
            }
            let snapshot = $module::snapshot(&state);
            let handles = joined((0..$module::dropped_count(&state))
                .map(|i| $module::dropped_handle(&state, i)));
            state = $module::take_dropped(state);
            assert_eq!($module::dropped_count(&state), 0);
            assert_eq!($module::snapshot(&state), snapshot);
            format!("{}|{snapshot}|{handles}", joined(codes))
        }

        fn $perf(wire: &str, cell: &str, repeats: usize) {
            let operations = ops(wire);
            let setup = if matches!(cell, "forget L" | "over tiny") {
                operations.len() - 1
            } else {
                0
            };
            let prepared: Vec<_> = (0..repeats).map(|_| operations[..setup]
                .iter().fold($module::segs_new(), $step)).collect();
            let mut outputs = Vec::with_capacity(repeats);
            let prior_allocs = ALLOCS.load(Relaxed);
            let start = Instant::now();
            for state in prepared {
                outputs.push(black_box(operations[setup..].iter().fold(black_box(state), $step)));
            }
            let elapsed = start.elapsed().as_nanos();
            let allocations = ALLOCS.load(Relaxed) - prior_allocs;
            eprintln!("{} {}", elapsed as f64 / repeats as f64,
                allocations as f64 / repeats as f64);
            black_box(outputs);
            println!("{}", $case(wire));
        }
    };
}

lane!(hand, hand_case, hand_perf, hand_step);
lane!(pruv, pruv_case, pruv_perf, pruv_step);

fn main() {
    let mut args = std::env::args().skip(1);
    let (case, perf): (fn(&str) -> String, fn(&str, &str, usize)) =
        match args.next().as_deref() {
            Some("hand") => (hand_case, hand_perf),
            Some("pruv") => (pruv_case, pruv_perf),
            _ => panic!("expected hand or pruv"),
        };
    let mut lines = io::stdin().lock().lines().map(Result::unwrap);
    if let Some(cell) = args.next() {
        perf(&lines.next().unwrap(), &cell, args.next().unwrap().parse().unwrap());
    } else {
        let mut output = io::BufWriter::new(io::stdout().lock());
        for line in lines {
            writeln!(output, "{}", case(&line)).unwrap();
        }
    }
}
