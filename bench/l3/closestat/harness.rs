#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;
#[cfg(hand_only)]
use hand as sol;

use std::hint::black_box;
use std::time::Instant;

fn decode(token: &str) -> String {
    if token == "-" {
        return String::new();
    }
    let bytes = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn number(words: &mut std::str::SplitWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

fn flag(words: &mut std::str::SplitWhitespace<'_>) -> bool {
    match number(words) {
        0 => false,
        1 => true,
        _ => panic!("invalid flag"),
    }
}

fn cases(path: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let active = number(&mut words);
        let preparing = number(&mut words);
        let exporting = flag(&mut words);
        let mut turn_ids = Vec::new();
        let mut completed = Vec::new();
        for _ in 0..number(&mut words) {
            turn_ids.push(decode(words.next().unwrap()));
            completed.push(flag(&mut words));
        }
        let mut run_from = Vec::new();
        let mut run_to = Vec::new();
        let mut run_turn = Vec::new();
        let mut compaction = Vec::new();
        for _ in 0..active {
            run_from.push(number(&mut words));
            run_to.push(number(&mut words));
            run_turn.push(decode(words.next().unwrap()));
            compaction.push(flag(&mut words));
        }
        let mut temporary = Vec::new();
        let mut override_code = Vec::new();
        let mut run_as = Vec::new();
        let mut assistant = Vec::new();
        for _ in 0..number(&mut words) {
            temporary.push(flag(&mut words));
            override_code.push(number(&mut words));
            run_as.push(flag(&mut words));
            assistant.push(flag(&mut words));
        }
        assert!(words.next().is_none());

        macro_rules! evaluate {
            ($implementation:ident) => {{
                let rows = $implementation::ending_rows_new(turn_ids.clone(), &completed,
                    &run_from, &run_to, run_turn.clone(), &compaction);
                [
                    $implementation::ending(&rows),
                    $implementation::active_total(active, preparing, exporting),
                    $implementation::temporary_count(&temporary),
                    $implementation::stricter_count(&override_code, &run_as, &assistant),
                ]
            }};
        }
        println!("{:?}\t{:?}", evaluate!(hand), evaluate!(sol));
    }
}

fn perf_cell(name: &str, rounds: usize, expected: i64, hand: impl Fn() -> i64, pruv: impl Fn() -> i64) {
    let mut samples = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    assert_eq!(hand(), expected);
    assert_eq!(pruv(), expected);
    for round in 0..rounds {
        for slot in [round % 2, 1 - round % 2] {
            let start = Instant::now();
            let result = black_box(if slot == 0 { hand() } else { pruv() });
            let elapsed = start.elapsed().as_nanos();
            assert_eq!(result, expected);
            samples[slot].push(elapsed);
        }
    }
    for times in &mut samples {
        times.sort_unstable();
    }
    let hand_ns = samples[0][rounds / 2];
    let pruv_ns = samples[1][rounds / 2];
    println!("{name}: hand={hand_ns} ns, Pruv={pruv_ns} ns, ratio={:.3}",
             pruv_ns as f64 / hand_ns.max(1) as f64);
}

fn perf(rounds: usize) {
    let turn_ids: Vec<_> = (0..4000).map(|i| format!("turn-{i}")).collect();
    let completed: Vec<_> = (0..4000).map(|i| i % 200 == 199).collect();
    let run_from: Vec<_> = (0..20).map(|i| i * 200).collect();
    let run_to: Vec<_> = (1..=20).map(|i| i * 200).collect();
    let run_turn: Vec<_> = run_to.iter().map(|&end| turn_ids[(end - 1) as usize].clone()).collect();
    let compaction = [false; 20];
    macro_rules! ending {
        ($implementation:ident) => {{
            let rows = $implementation::ending_rows_new(black_box(&turn_ids).clone(),
                black_box(&completed), black_box(&run_from), black_box(&run_to),
                black_box(&run_turn).clone(), black_box(&compaction));
            $implementation::ending(black_box(&rows))
        }};
    }
    perf_cell("ending M", rounds, 20, || ending!(hand), || ending!(sol));

    let temporary: Vec<_> = (0..100_000).map(|i| i % 2 == 0).collect();
    perf_cell("temporary_count L", rounds, 50_000,
              || hand::temporary_count(black_box(&temporary)),
              || sol::temporary_count(black_box(&temporary)));

    let override_code: Vec<_> = (0..100_000).map(|i| i % 4 - 1).collect();
    let run_as: Vec<_> = (0..100_000).map(|i| i % 8 == 2).collect();
    let assistant: Vec<_> = (0..100_000).map(|i| i % 8 == 3).collect();
    macro_rules! stricter {
        ($implementation:ident) => {
            $implementation::stricter_count(black_box(&override_code), black_box(&run_as),
                                            black_box(&assistant))
        };
    }
    perf_cell("stricter_count L", rounds, 25_000, || stricter!(hand), || stricter!(sol));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("unknown mode"),
    }
}
