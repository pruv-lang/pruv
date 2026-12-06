#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

macro_rules! step {
    ($lane:ident, $args:expr) => {{
        let [same_before, same_state, same_status, start_ms, state_ms, status_ms,
            conn, status, has_apply, ok, new_pending] = $args;
        let mut trace = String::new();
        let mut pending = "old";
        'flow: {
            let before = $lane::before_state(same_before != 0, $lane::is_overdue(start_ms));
            match before {
                0 => { pending = "new"; break 'flow; }
                1 => { trace.push_str("UD"); pending = "none"; break 'flow; }
                2 => trace.push('Q'),
                _ => panic!("invalid before_state result {before}"),
            }
            let conn = if conn == -2 { -1 } else { conn };
            let after = $lane::after_state(same_state != 0, $lane::is_overdue(state_ms), conn);
            match after {
                0 => { pending = "new"; break 'flow; }
                1 => { trace.push_str("UD"); pending = "none"; break 'flow; }
                2 => { trace.push_str("MD"); pending = "none"; break 'flow; }
                3 => { trace.push_str("LD"); pending = "none"; break 'flow; }
                4 => trace.push('S'),
                5 => { trace.push('R'); break 'flow; }
                _ => panic!("invalid after_state result {after}"),
            }
            let verdict = match status {
                0 => $lane::judge_host(true, false, true, false, true),
                1 => $lane::judge_host(true, false, false, false, true),
                2 => $lane::judge_host(true, false, true, false, false),
                _ => -1,
            };
            let after = $lane::after_status(same_status != 0, $lane::is_overdue(status_ms), status >= 0, verdict);
            match after {
                0 => pending = "new",
                1 => { trace.push_str("UD"); pending = "none"; }
                2 => { trace.push_str("FD"); pending = "none"; }
                3 => {
                    trace.push('D');
                    pending = "none";
                    if has_apply != 0 {
                        trace.push('A');
                        if new_pending != 0 {
                            pending = "new";
                        }
                        if $lane::after_apply(ok != 0, new_pending != 0) {
                            trace.push('N');
                        }
                    }
                }
                4 => trace.push('R'),
                _ => panic!("invalid after_status result {after}"),
            }
        }
        format!("{trace}:{pending}")
    }};
}

macro_rules! evaluate {
    ($lane:ident, $op:expr, $args:expr) => {{
        let a: &[i64] = $args;
        let b = |i: usize| a[i] != 0;
        match $op {
            "step" => step!($lane, <[i64; 11]>::try_from(a).unwrap()),
            "side" => $lane::side_of(a[0], a[1]).to_string(),
            "plan" => $lane::pair_plan(a[0], a[1], a[2]).to_string(),
            "keeps" => u8::from($lane::keeps_apply_error(a[0])).to_string(),
            "judge" => $lane::judge_host(b(0), b(1), b(2), b(3), b(4)).to_string(),
            "limit" => $lane::give_up_ms().to_string(),
            "overdue" => u8::from($lane::is_overdue(a[0])).to_string(),
            "notice" => u8::from($lane::clears_notice(a[0], b(1), a[2], b(3), a[4])).to_string(),
            "missing" => $lane::after_status(b(0), b(1), false, a[2]).to_string(),
            _ => panic!("invalid fixture operation"),
        }
    }};
}

fn median_ns(rounds: usize, iterations: usize, mut cell: impl FnMut(i64) -> i64) -> u128 {
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let start = Instant::now();
        for i in 0..iterations {
            black_box(cell(black_box(i as i64)));
        }
        samples.push(start.elapsed().as_nanos());
    }
    samples.sort_unstable();
    samples[rounds / 2]
}

fn perf(rounds: usize, iterations: usize) {
    macro_rules! cells {
        ($lane:ident) => {{
            let plan = median_ns(rounds, iterations, |i| {
                $lane::pair_plan(i & 15, (i >> 4) & 3, (i >> 6) & 3)
            });
            let judge = median_ns(rounds, iterations, |i| {
                $lane::judge_host(i & 1 != 0, i & 2 != 0, i & 4 != 0, i & 8 != 0, i & 16 != 0)
            });
            [plan, judge]
        }};
    }
    let hand = cells!(hand);
    let pruv = cells!(sol);
    for (i, name) in ["pair_plan", "judge_host"].iter().enumerate() {
        let ratio = pruv[i] as f64 / hand[i].max(1) as f64;
        println!("{name}: hand {} ns, Pruv {} ns, ratio {ratio:.3}", hand[i], pruv[i]);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                let mut fields = line.split_whitespace();
                let op = fields.next().unwrap();
                let args: Vec<i64> = fields.map(|v| v.parse().unwrap()).collect();
                println!("{}|{}", evaluate!(hand, op, &args), evaluate!(sol, op, &args));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
