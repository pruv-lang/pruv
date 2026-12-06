#[cfg_attr(pruv, path = "@SOL@")]
#[cfg_attr(not(pruv), path = "@HAND@")]
mod implementation;
#[cfg(pruv)]
#[path = "@HAND@"]
mod hand;

fn decode(token: &str) -> String {
    let bytes = token.as_bytes().chunks_exact(2);
    assert!(bytes.remainder().is_empty());
    String::from_utf8(bytes.map(|pair| {
        u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
    }).collect()).unwrap()
}

fn case_result(line: &str) -> i64 {
    use implementation::*;
    let mut args = line.split('\t');
    let entry = args.next().unwrap();
    let mut next = || args.next().unwrap();
    let result = match entry {
        "stat" => proc_kind(&decode(next())),
        "begin" => proc_start_begin(&decode(next())),
        "len" => proc_start_len(&decode(next())),
        "flags" => fd_flags(&decode(next())),
        "target" => i64::from(fd_target_ok(&decode(next()))),
        "close" => fd_closable(next().parse().unwrap(), &decode(next()), &decode(next()),
            next().parse().unwrap(), next() == "1"),
        "inherit" => inherit_class(next().parse().unwrap(), next() == "1", &decode(next()),
            next().parse().unwrap()),
        "helper" => helper_failure_kind(&decode(next())),
        _ => panic!("unknown entry {entry}"),
    };
    assert!(args.next().is_none());
    result
}

#[cfg(pruv)]
fn measure<T>(label: &str, inputs: &[T], rounds: usize, hand: fn(&T) -> i64, pruv: fn(&T) -> i64) {
    use std::{hint::black_box, time::Instant};

    assert!(rounds > 0);
    let sample = |evaluate: fn(&T) -> i64| {
        let started = Instant::now();
        let checksum = black_box(inputs).iter().fold(0i64, |sum, row| {
            sum.wrapping_mul(31).wrapping_add(evaluate(row))
        });
        (started.elapsed().as_nanos() as f64 / inputs.len() as f64, black_box(checksum))
    };
    let mut hand_times = Vec::with_capacity(rounds);
    let mut pruv_times = Vec::with_capacity(rounds);
    for round in 0..rounds {
        let (h, p) = if round % 2 == 0 {
            let h = sample(hand);
            (h, sample(pruv))
        } else {
            let p = sample(pruv);
            (sample(hand), p)
        };
        assert_eq!(h.1, p.1, "{label}, round {round}");
        hand_times.push(h.0);
        pruv_times.push(p.0);
    }
    let median = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        (times[(rounds - 1) / 2] + times[rounds / 2]) / 2.0
    };
    let hand_ns = median(hand_times);
    let pruv_ns = median(pruv_times);
    println!("{label}: hand {hand_ns:.2} ns/call, Pruv {pruv_ns:.2} ns/call, {:.3}x", pruv_ns / hand_ns);
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    let stats: Vec<_> = (0..100_000).map(|i| {
        let state = if i % 11 == 0 { "Z" } else { "S" };
        format!("{i} (worker ) slot {i}) {state}{}{i}", " 0".repeat(18) + " ")
    }).collect();
    measure("proc_start_begin L", &stats, rounds,
        |s| hand::proc_start_begin(s), |s| implementation::proc_start_begin(s));

    let fds: Vec<_> = (0..200_000i64).map(|i| {
        let target = if i % 11 == 0 { "/dev/null".to_owned() } else { format!("pipe:[{i}]") };
        let link = if i % 7 == 0 { "pipe:[0]".to_owned() } else { target.clone() };
        let flags = [-1, 0, 524288, 524287][(i % 4) as usize];
        (i, target, link, flags, i % 13 == 0)
    }).collect();
    measure("fd_closable M", &fds, rounds,
        |(fd, t, l, f, seen)| hand::fd_closable(*fd, t, l, *f, *seen),
        |(fd, t, l, f, seen)| implementation::fd_closable(*fd, t, l, *f, *seen));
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
