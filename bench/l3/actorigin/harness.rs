#[cfg_attr(pruv, path = "@SOL@")]
#[cfg_attr(not(pruv), path = "@HAND@")]
mod implementation;
#[cfg(pruv)]
#[path = "@HAND@"]
mod hand;

type Flags = [bool; 12];

macro_rules! verdict {
    ($implementation:ident, $flags:expr) => {{
        let [local, host, state, device, revoked, live, live_revoked, web, zero, person,
            device_full, live_full] = $flags;
        $implementation::origin_verdict(
            local, host, state, device, revoked, live, live_revoked, web, zero, person,
            device_full, live_full,
        )
    }};
}

fn case_result(line: &str) -> i64 {
    let mut input = line.split_whitespace();
    let entry = input.next().expect("missing entry");
    let mut flags = input.map(|token| match token {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {token}"),
    });
    let result = match entry {
        "window_origin_code" => implementation::window_origin_code(flags.next().expect("missing flag")),
        "origin_verdict" => {
            let tuple: Flags = std::array::from_fn(|_| flags.next().expect("missing flag"));
            verdict!(implementation, tuple)
        }
        _ => panic!("unknown entry {entry}"),
    };
    assert!(flags.next().is_none(), "extra flags");
    result
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};

    assert!(rounds > 0);
    let inputs: Vec<Flags> = (0..200_000usize)
        .map(|i| std::array::from_fn(|bit| ((i * 4051) >> bit) & 1 != 0))
        .collect();
    let sample = |evaluate: fn(Flags) -> i64| {
        let start = Instant::now();
        let checksum = black_box(&inputs).iter().copied().map(evaluate).sum::<i64>();
        (start.elapsed().as_nanos() as f64, black_box(checksum))
    };
    let sample_hand = || sample(|flags| verdict!(hand, flags));
    let sample_pruv = || sample(|flags| verdict!(implementation, flags));
    let mut hand_times = Vec::with_capacity(rounds);
    let mut pruv_times = Vec::with_capacity(rounds);
    for round in 0..rounds {
        let (hand, pruv) = if round % 2 == 0 {
            let hand = sample_hand();
            (hand, sample_pruv())
        } else {
            let pruv = sample_pruv();
            (sample_hand(), pruv)
        };
        assert_eq!(hand.1, pruv.1, "origin_verdict M, round {round}");
        hand_times.push(hand.0);
        pruv_times.push(pruv.0);
    }
    let median_per_call = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        (times[(rounds - 1) / 2] + times[rounds / 2]) / (2.0 * inputs.len() as f64)
    };
    let hand_ns = median_per_call(hand_times);
    let pruv_ns = median_per_call(pruv_times);
    println!("origin_verdict M (smoke): hand {hand_ns:.2} ns/call, Pruv {pruv_ns:.2} ns/call, {:.3}x",
        pruv_ns / hand_ns);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_, mode, file] if mode == "cases" => {
            for line in std::fs::read_to_string(file).unwrap().lines() {
                println!("{}", case_result(line));
            }
        }
        #[cfg(pruv)]
        [_, mode, rounds] if mode == "perf" => perf(rounds.parse().unwrap()),
        _ => panic!("expected cases <file> or perf <rounds> with Pruv bindings"),
    }
}
