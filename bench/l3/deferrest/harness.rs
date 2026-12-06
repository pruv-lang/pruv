#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;

#[cfg(pruv)]
use std::hint::black_box;
#[cfg(pruv)]
use std::time::Instant;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn number(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        match self.number() {
            0 => false,
            1 => true,
            other => panic!("invalid flag {other}"),
        }
    }
}

macro_rules! run_case {
    ($module:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let entry = input.0.next().unwrap();
        match entry {
            "next_delay" => $module::next_delay(input.number()).to_string(),
            "schedule_gate" => $module::schedule_gate(input.flag(), input.flag()).to_string(),
            "restart_gate" => $module::restart_gate(input.number(), input.flag(), input.flag()).to_string(),
            "poll_step" => $module::poll_step(
                input.flag(), input.flag(), input.number(), input.number(),
                input.flag(), input.flag(), input.flag(), input.flag(),
            ).to_string(),
            "poll_trace" => {
                let len = input.number();
                let mut delay = 1000;
                let mut failed_since = None;
                let mut trace = Vec::new();
                for _ in 0..len {
                    let read_ok = input.flag();
                    let current = input.flag();
                    let now = input.number();
                    let failed_ms = if read_ok {
                        failed_since = None;
                        0
                    } else if current {
                        now - *failed_since.get_or_insert(now)
                    } else {
                        now - failed_since.unwrap_or(now)
                    };
                    let code = $module::poll_step(
                        read_ok, current, failed_ms, delay,
                        input.flag(), input.flag(), input.flag(), input.flag(),
                    );
                    trace.push(code.to_string());
                    if code < 1000 { break; }
                    delay = code;
                }
                trace.join(",")
            }
            _ => panic!("unknown entry {entry}"),
        }
    }};
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    let mut rng = 1_u64;
    let poll_inputs: Vec<_> = (0..100_000).map(|_| {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let flag = |bit: u32| ((rng >> bit) & 1) != 0_u64;
        let delay = [1000, 2000, 4000, 8000, 10000][(rng as usize >> 6) % 5];
        let failed_ms = ((rng >> 24) % 240_001) as i64;
        (flag(0), flag(1), failed_ms, delay, flag(2), flag(3), flag(4), flag(5))
    }).collect();

    macro_rules! cell {
        ($name:literal, $inputs:expr, $call:ident, ($($arg:ident),+)) => {{
            let inputs = $inputs;
            macro_rules! timed {
                ($module:ident) => {{
                    let start = Instant::now();
                    let mut checksum = 0i64;
                    for &($($arg,)+) in inputs {
                        checksum += black_box($module::$call($(black_box($arg)),+));
                    }
                    (start.elapsed().as_nanos() as f64 / inputs.len() as f64, checksum)
                }};
            }
            let mut hand_times = Vec::with_capacity(rounds);
            let mut pruv_times = Vec::with_capacity(rounds);
            for round in 0..rounds {
                let ((hand_ns, hand_sum), (pruv_ns, pruv_sum)) = if round % 2 == 0 {
                    (timed!(hand), timed!(sol))
                } else {
                    let pruv = timed!(sol);
                    (timed!(hand), pruv)
                };
                assert_eq!(hand_sum, pruv_sum, "{} checksum", $name);
                hand_times.push(hand_ns);
                pruv_times.push(pruv_ns);
            }
            let median = |mut times: Vec<f64>| {
                times.sort_by(f64::total_cmp);
                (times[(rounds - 1) / 2] + times[rounds / 2]) / 2.0
            };
            let hand_ns = median(hand_times);
            let pruv_ns = median(pruv_times);
            println!("{} hand {:.2} ns/call Pruv {:.2} ns/call ratio {:.3}",
                $name, hand_ns, pruv_ns, pruv_ns / hand_ns);
        }};
    }

    let delays: Vec<_> = (0..4096).map(|i| ([0, 1, 4999, 5000, 5001, 10000][i % 6],)).collect();
    let schedule: Vec<_> = (0..4096).map(|i| (i & 1 != 0, i & 2 != 0)).collect();
    let restart: Vec<_> = (0..4096).map(|i| (i & 1, i & 2 != 0, i & 4 != 0)).collect();
    cell!("poll_step", &poll_inputs, poll_step, (read_ok, current, ms, delay, active, delegations, ending, storage));
    cell!("next_delay", &delays, next_delay, (delay));
    cell!("schedule_gate", &schedule, schedule_gate, (status, applying));
    cell!("restart_gate", &restart, restart_gate, (kind, ready, restart));
}

fn main() {
    let mut args = std::env::args().skip(1);
    match (args.next().as_deref(), args.next()) {
        (Some("cases"), Some(path)) => {
            let cases = std::fs::read_to_string(path).unwrap();
            for line in cases.lines() {
                let hand = run_case!(hand, line);
                #[cfg(pruv)]
                println!("{}|{}", hand, run_case!(sol, line));
                #[cfg(not(pruv))]
                println!("{hand}");
            }
        }
        #[cfg(pruv)]
        (Some("perf"), Some(rounds)) => {
            let rounds = rounds.parse().unwrap();
            assert!(rounds > 0);
            perf(rounds);
        }
        _ => panic!("expected cases <file> or perf <rounds>"),
    }
}
