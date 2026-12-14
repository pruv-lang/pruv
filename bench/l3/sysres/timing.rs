// Both implementations see the same prepared, typed traces in one process.
use std::hint::black_box;
use std::time::Instant;

struct Step {
    at: f64,
    next: Option<i64>,
    expected: Option<i64>,
    reset: bool,
    race: bool,
    warm: bool,
}

struct Trace {
    kind: u8,
    steps: Vec<Step>,
}

macro_rules! replay {
    ($module:ident) => {{
        use $module::{empty, read, Kind};
        |trace: &Trace| {
            let kind = match trace.kind {
                0 => Kind::Hardware,
                1 => Kind::Disks,
                _ => Kind::OneSecond,
            };
            let mut state = empty();
            for x in &trace.steps {
                let r = read(
                    &mut state, kind, x.at, x.next, x.expected, x.reset, x.race, x.warm,
                );
                black_box((r.started, r.value));
            }
            black_box(state);
        }
    }};
}

fn timed(traces: &[Trace], run: impl Fn(&Trace)) -> f64 {
    const ROUNDS: usize = 100_000;
    let steps: usize = traces.iter().map(|t| t.steps.len()).sum();
    let start = Instant::now();
    for _ in 0..ROUNDS {
        for trace in traces {
            run(black_box(trace));
        }
    }
    start.elapsed().as_secs_f64() * 1e9 / (ROUNDS * steps) as f64
}

fn main() {
    let mut traces = Vec::new();
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let kind = words.next().unwrap().parse().unwrap();
        let mut steps = Vec::new();
        while let Some(at) = words.next() {
            let mut next = || words.next().unwrap();
            let optional = |s: &str| (s != "_").then(|| s.parse().unwrap());
            steps.push(Step {
                at: at.parse().unwrap(),
                next: optional(next()),
                expected: optional(next()),
                reset: next() == "1",
                race: next() == "1",
                warm: next() == "1",
            });
        }
        assert!(!steps.is_empty());
        traces.push(Trace { kind, steps });
    }
    assert!(!traces.is_empty());
    let hand = || timed(&traces, replay!(hand));
    let generated = || timed(&traces, replay!(generated));
    match std::env::args().nth(1).as_deref() {
        Some("hand") => {
            hand();
        }
        Some("generated") => {
            generated();
        }
        None => {
            hand();
            generated();
            for i in 0..12 {
                let (h, p) = if i % 2 == 0 {
                    (hand(), generated())
                } else {
                    let p = generated();
                    (hand(), p)
                };
                println!("{h} {p}");
            }
        }
        _ => unreachable!(),
    }
}
