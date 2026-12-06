#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn number(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.number() != 0
    }
}

macro_rules! run_case {
    ($module:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let entry = input.0.next().unwrap();
        let result = match entry {
            "idle_ms" => $module::idle_ms(),
            "publish_step_ms" => $module::publish_step_ms(),
            "due_at" => $module::due_at(input.number()),
            "rearm_after" => $module::rearm_after(input.number(), input.number()),
            "fire_step" => $module::fire_step(
                input.flag(), input.flag(), input.number(), input.number(),
                input.flag(), input.number(), input.flag(),
            ),
            "input_verdict" => $module::input_verdict(input.flag(), input.number(), input.number()),
            _ => panic!("Unknown entry: {entry}"),
        };
        assert!(input.0.next().is_none(), "Extra case fields");
        result
    }};
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};

    let fire_cases: Vec<_> = (0..100_000_i64)
        .map(|i| {
            let last = i * 1_001;
            let due = last + 120_000;
            (i % 7 != 0, i % 11 == 0, last, due + i % 3 - 1,
             i % 5 != 0, due + i % 2, i % 2 == 0)
        })
        .collect();
    let input_cases: Vec<_> = (0..100_000_i64)
        .map(|i| {
            let last = i * 997;
            (i % 7 != 0, last + 120_000 - (4_999 + i % 3), last)
        })
        .collect();

    macro_rules! sample {
        ($module:ident, $cell:expr) => {{
            let start = Instant::now();
            let mut checksum = 0;
            match $cell {
                0 => {
                    for &args in &fire_cases {
                        let (current, closed, last, now, has, published, touched) = black_box(args);
                        checksum += black_box($module::fire_step(
                            current, closed, last, now, has, published, touched,
                        ));
                    }
                }
                1 => {
                    for &args in &input_cases {
                        let (has, published, last) = black_box(args);
                        checksum += black_box($module::input_verdict(has, published, last));
                    }
                }
                _ => {
                    for i in 0..1_000 {
                        let last = black_box(i * 1_003);
                        let now = black_box(last + 119_999);
                        checksum += black_box($module::due_at(last));
                        checksum += black_box($module::rearm_after(last, now));
                    }
                }
            }
            (start.elapsed().as_nanos() as f64, checksum)
        }};
    }

    for (cell, (name, calls)) in [
        ("fire_step M", fire_cases.len()),
        ("input_verdict M", input_cases.len()),
        ("due_at + rearm_after", 2_000),
    ].into_iter().enumerate() {
        let mut hand_times = Vec::with_capacity(rounds);
        let mut pruv_times = Vec::with_capacity(rounds);
        for round in 0..rounds {
            let (hand, pruv) = if round % 2 == 0 {
                (sample!(hand, cell), sample!(sol, cell))
            } else {
                let pruv = sample!(sol, cell);
                (sample!(hand, cell), pruv)
            };
            assert_eq!(hand.1, pruv.1, "{name}, round {round}");
            hand_times.push(hand.0 / calls as f64);
            pruv_times.push(pruv.0 / calls as f64);
        }
        let median = |times: &mut [f64]| {
            times.sort_by(f64::total_cmp);
            (times[(rounds - 1) / 2] + times[rounds / 2]) / 2.0
        };
        let hand = median(&mut hand_times);
        let pruv = median(&mut pruv_times);
        println!("{name}: hand {hand:.2} ns/call, Pruv {pruv:.2} ns/call, {:.2}x", pruv / hand);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(pruv)]
    if args[1] == "perf" {
        let rounds = args[2].parse().unwrap();
        assert!(rounds > 0);
        perf(rounds);
        return;
    }
    assert_eq!(args[1], "cases");
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let hand = run_case!(hand, line);
        #[cfg(pruv)]
        println!("{hand}|{}", run_case!(sol, line));
        #[cfg(not(pruv))]
        println!("{hand}");
    }
}
