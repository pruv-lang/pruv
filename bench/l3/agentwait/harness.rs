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

    fn text(&mut self) -> String {
        let hex = self.0.next().unwrap().strip_prefix('x').unwrap().as_bytes();
        assert_eq!(hex.len() % 2, 0);
        let bytes = hex.chunks_exact(2).map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
        }).collect();
        String::from_utf8(bytes).unwrap()
    }
}

macro_rules! run_case {
    ($module:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let result = match input.0.next().unwrap() {
            "wait_text_limit" => $module::wait_text_limit(),
            "wait_poll_ms" => $module::wait_poll_ms(),
            "wait_value_code" => $module::wait_value_code(input.number(), input.number()),
            "wait_step" => $module::wait_step(
                input.flag(), input.flag(), input.flag(), input.flag(),
                input.number(), input.number(), input.number(),
            ),
            "text_found" => $module::text_found(&input.text(), &input.text()),
            entry => panic!("unknown entry {entry}"),
        };
        assert!(input.0.next().is_none());
        result
    }};
}

#[cfg(pruv)]
fn measure_cell(name: &str, rounds: usize, calls: usize, hand: impl Fn() -> i64, pruv: impl Fn() -> i64) {
    use std::time::Instant;
    fn sample(run: &impl Fn() -> i64) -> (f64, i64) {
        let start = Instant::now();
        let checksum = std::hint::black_box(run());
        (start.elapsed().as_nanos() as f64, checksum)
    }

    assert!(rounds > 0);
    let mut hand_times = Vec::new();
    let mut pruv_times = Vec::new();
    for round in 0..rounds {
        let (hand_sample, pruv_sample) = if round % 2 == 0 {
            let hand_sample = sample(&hand);
            (hand_sample, sample(&pruv))
        } else {
            let pruv_sample = sample(&pruv);
            (sample(&hand), pruv_sample)
        };
        assert_eq!(hand_sample.1, pruv_sample.1, "{name}, round {round}");
        hand_times.push(hand_sample.0 / calls as f64);
        pruv_times.push(pruv_sample.0 / calls as f64);
    }
    let median = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        (times[(rounds - 1) / 2] + times[rounds / 2]) / 2.0
    };
    let hand_ns = median(hand_times);
    let pruv_ns = median(pruv_times);
    println!("{name}: hand {hand_ns:.2} ns/call, Pruv {pruv_ns:.2} ns/call, {:.3}x", pruv_ns / hand_ns);
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    use std::hint::black_box;
    let steps: Vec<_> = (0..100_000).map(|i| {
        (i & 1 != 0, i & 2 != 0, i & 4 != 0, i & 8 != 0, i % 7, i % 401, 200)
    }).collect();
    let values: Vec<_> = (0..3).flat_map(|kind| (0..5).map(move |value| (kind, value))).collect();
    let body = "a".repeat(200 * 1024 - 4) + "tail";
    let needles = ["tail", "absent"];
    macro_rules! steps {
        ($m:ident) => {
            black_box(&steps).iter().map(|&(text, selector, reference, gone, found, now, deadline)| {
                $m::wait_step(text, selector, reference, gone, found, now, deadline)
            }).sum()
        };
    }
    macro_rules! texts {
        ($m:ident) => {
            black_box(&needles).iter().map(|needle| $m::text_found(black_box(&body), needle)).sum()
        };
    }
    macro_rules! values {
        ($m:ident) => {
            black_box(&values).iter().map(|&(kind, value)| $m::wait_value_code(kind, value)).sum()
        };
    }
    measure_cell("wait_step M", rounds, steps.len(), || steps!(hand), || steps!(sol));
    measure_cell("text_found L", rounds, needles.len(), || texts!(hand), || texts!(sol));
    measure_cell("wait_value_code tiny", rounds, values.len(), || values!(hand), || values!(sol));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_, mode, file] if mode == "cases" => {
            for line in std::fs::read_to_string(file).unwrap().lines() {
                let expected = run_case!(hand, line);
                #[cfg(pruv)]
                println!("{}|{}", expected, run_case!(sol, line));
                #[cfg(not(pruv))]
                println!("{}", expected);
            }
        }
        #[cfg(pruv)]
        [_, mode, rounds] if mode == "perf" => perf(rounds.parse().unwrap()),
        _ => panic!("expected cases <file> or perf <rounds> with Pruv bindings"),
    }
}
