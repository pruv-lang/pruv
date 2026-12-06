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

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> i64 {
            match fields {
                ["I", text] => i64::from($module::tab_id_ok(&decode(text))),
                ["T", has_tab, text] => $module::effect_target(flag(has_tab), &decode(text)),
                ["R", kind, outcome, acted] => $module::effect_result(
                    kind.parse().unwrap(), outcome.parse().unwrap(), flag(acted),
                ),
                ["S", steps, dropped, images, pending] => i64::from($module::step_image_allowed(
                    steps.parse().unwrap(), dropped.parse().unwrap(),
                    images.parse().unwrap(), pending.parse().unwrap(),
                )),
                _ => panic!("invalid wire input {fields:?}"),
            }
        }
    };
}
lane!(hand, eval_hand);
lane!(sol, eval_pruv);

fn compare(path: &str, evaluate: fn(&[&str]) -> i64) -> ExitCode {
    let data = fs::read_to_string(path).unwrap();
    let mut cases = 0;
    let mut mismatches = 0;
    for (index, line) in data.lines().enumerate() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        let (expected, input) = fields.split_last().unwrap();
        let expected = expected.parse::<i64>().unwrap();
        let actual = evaluate(input);
        cases += 1;
        if actual != expected {
            mismatches += 1;
            if mismatches <= 10 {
                eprintln!("case {} ({}): expected {}, got {}", index + 1, input[0], expected, actual);
            }
        }
    }
    assert!(cases > 0);
    println!("{cases} cases, {mismatches} mismatches");
    ExitCode::from(u8::from(mismatches != 0))
}

fn measure(repetitions: usize, mut call: impl FnMut()) -> u128 {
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
    let id = "a".repeat(63) + "/";
    macro_rules! cell {
        ($label:literal, $function:ident, $reps:expr, $($arg:expr),+) => {
            smoke_cell($label, rounds, $reps,
                || { black_box(hand::$function($(black_box($arg)),+)); },
                || { black_box(sol::$function($(black_box($arg)),+)); });
        };
    }
    cell!("tab_id_ok M", tab_id_ok, 250_000, id.as_str());
    cell!("effect_result tiny", effect_result, 2_000_000, 3, 2, true);
    cell!("effect_target tiny", effect_target, 2_000_000, true, "a");
    cell!("step_image_allowed tiny", step_image_allowed, 2_000_000, 198, 1, 58, 1);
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
