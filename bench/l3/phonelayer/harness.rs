#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

fn decode(word: &str) -> String {
    let hex = word.strip_prefix('x').unwrap();
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn flag(word: &str) -> bool {
    match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {word}"),
    }
}

fn number(word: &str) -> i64 {
    word.parse().unwrap()
}

fn list(word: &str) -> Vec<i64> {
    if word == "-" { Vec::new() } else { word.split(',').map(number).collect() }
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["L", state, policy, parse] =>
                    $module::layer_verdict(number(state), flag(policy), flag(parse)).to_string(),
                ["Z", flags, resolved] =>
                    $module::resolution_verdict(&list(flags), flag(resolved)).to_string(),
                ["Y", scope, project] => $module::layers_for(number(scope), flag(project)).to_string(),
                ["P", scope, g, p, s] =>
                    $module::revision_pick(number(scope), flag(g), flag(p), flag(s)).to_string(),
                ["E", flags, reasons, revision, literal, can] =>
                    $module::edit_verdict(&list(flags), &list(reasons), number(revision), flag(literal), flag(can)).to_string(),
                ["F", index] => (if $module::rule_field_kept(number(index)) { "1" } else { "0" }).to_string(),
                _ => panic!("invalid wire input {fields:?}"),
            }
        }
    };
}
lane!(hand, eval_hand);
lane!(sol, eval_pruv);

fn compare(path: &str, evaluate: fn(&[&str]) -> String) -> ExitCode {
    let data = fs::read_to_string(path).unwrap();
    let mut cases = 0;
    let mut mismatches = 0;
    for (index, line) in data.lines().enumerate() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        let (expected, input) = fields.split_last().unwrap();
        let expected = if expected.starts_with('x') { decode(expected) } else { expected.to_string() };
        let actual = evaluate(input);
        cases += 1;
        if actual != expected {
            mismatches += 1;
            if mismatches <= 10 {
                let expected_head: String = expected.chars().take(80).collect();
                let actual_head: String = actual.chars().take(80).collect();
                eprintln!("case {} ({}): expected {:.80?} ({} bytes), got {:.80?} ({} bytes)",
                    index + 1, input[0], expected_head, expected.len(), actual_head, actual.len());
            }
        }
    }
    assert!(cases > 0);
    println!("{cases} cases, {mismatches} mismatches");
    ExitCode::from(u8::from(mismatches != 0))
}

fn measure(repetitions: usize, call: &mut impl FnMut()) -> u128 {
    let start = Instant::now();
    for _ in 0..repetitions {
        call();
    }
    start.elapsed().as_nanos()
}

fn smoke_cell(name: &str, rounds: usize, repetitions: usize, mut hand: impl FnMut(), mut pruv: impl FnMut()) {
    hand();
    pruv();
    let (mut h, mut p) = (0, 0);
    for round in 0..rounds {
        if round % 2 == 0 {
            h += measure(repetitions, &mut hand);
            p += measure(repetitions, &mut pruv);
        } else {
            p += measure(repetitions, &mut pruv);
            h += measure(repetitions, &mut hand);
        }
    }
    println!("smoke {name}: {:.3}x Pruv/hand", p as f64 / h as f64);
}

fn smoke(rounds: usize) {
    // M: long layer lists, all ok (the full scan is the worst case).
    let flags: Vec<i64> = vec![1; 4096];
    let reasons: Vec<i64> = vec![0; 4096];
    smoke_cell("resolution_verdict M", rounds, 20_000,
        || { black_box(hand::resolution_verdict(black_box(&flags), black_box(true))); },
        || { black_box(sol::resolution_verdict(black_box(&flags), black_box(true))); });
    smoke_cell("edit_verdict M", rounds, 20_000,
        || { black_box(hand::edit_verdict(black_box(&flags), black_box(&reasons), black_box(1), black_box(false), black_box(true))); },
        || { black_box(sol::edit_verdict(black_box(&flags), black_box(&reasons), black_box(1), black_box(false), black_box(true))); });
    // Tiny cells, smoke only (LMAPJE-P1): looped inside the timer.
    smoke_cell("layer_verdict tiny", rounds, 2_000_000,
        || { black_box(hand::layer_verdict(black_box(0), black_box(true), black_box(true))); },
        || { black_box(sol::layer_verdict(black_box(0), black_box(true), black_box(true))); });
    smoke_cell("layers_for tiny", rounds, 2_000_000,
        || { black_box(hand::layers_for(black_box(2), black_box(true))); },
        || { black_box(sol::layers_for(black_box(2), black_box(true))); });
    smoke_cell("revision_pick tiny", rounds, 2_000_000,
        || { black_box(hand::revision_pick(black_box(1), black_box(true), black_box(true), black_box(false))); },
        || { black_box(sol::revision_pick(black_box(1), black_box(true), black_box(true), black_box(false))); });
    smoke_cell("rule_field_kept tiny", rounds, 2_000_000,
        || { black_box(hand::rule_field_kept(black_box(3))); },
        || { black_box(sol::rule_field_kept(black_box(3))); });
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().collect();
    match args.as_slice() {
        [_, lane, path] if lane == "hand" => compare(path, eval_hand),
        [_, lane, path] if lane == "pruv" => compare(path, eval_pruv),
        [_, lane, rounds] if lane == "perf" => {
            smoke(rounds.parse().unwrap());
            ExitCode::SUCCESS
        }
        _ => panic!("expected hand/pruv CASES or perf ROUNDS"),
    }
}
