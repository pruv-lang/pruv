#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

fn number<T: std::str::FromStr>(word: &str) -> T {
    word.parse().ok().expect("invalid number")
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["T", state] => $module::choices_for(number(state)).to_string(),
                ["M", state, choice] =>
                    u8::from($module::choice_ok(number(state), number(choice))).to_string(),
                ["S", origin, same, existing] =>
                    $module::item_state(number(origin), number(same), number(existing)).to_string(),
                ["C", available, cards @ ..] => {
                    assert_eq!(cards.len() % 3, 0);
                    let mut available = number(available);
                    let mut codes = Vec::new();
                    for card in cards.chunks_exact(3) {
                        let decision = $module::card_decision(
                            number(card[0]), number(card[1]), available, number(card[2]));
                        codes.push(decision.choices.to_string());
                        available = decision.available;
                    }
                    codes.push(available.to_string());
                    codes.join(",")
                }
                ["V", selected, pairs @ ..] => {
                    let (selected, items) = pairs.split_at(2 * number::<usize>(selected));
                    let (keys, choices) = columns(selected);
                    let (item_keys, states) = columns(items);
                    $module::chosen_valid(&keys, &choices, &item_keys, &states).to_string()
                }
                _ => panic!("invalid case row"),
            }
        }
    };
}

fn columns(fields: &[&str]) -> (Vec<i64>, Vec<i64>) {
    assert_eq!(fields.len() % 2, 0);
    fields.chunks_exact(2).map(|pair| (number::<i64>(pair[0]), number::<i64>(pair[1]))).unzip()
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
        let actual = evaluate(input);
        cases += 1;
        if actual != *expected {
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
    macro_rules! cell {
        ($function:ident, $facts:expr, $($arg:ident),+) => {
            smoke_cell(concat!(stringify!($function), " tiny"), rounds, 1_000_000,
                || { let ($($arg,)+) = black_box($facts); black_box(hand::$function($($arg),+)); },
                || { let ($($arg,)+) = black_box($facts); black_box(sol::$function($($arg),+)); });
        };
    }
    cell!(choices_for, (2,), state);
    cell!(choice_ok, (2, 3), state, choice);
    cell!(item_state, (1, 0, 1), origin, same, existing);
    cell!(card_decision, (0, 0, 1025, 0), large, existing, available, state);
    cell!(chosen_valid, (&[0], &[2], &[0], &[4]), keys, choices, item_keys, states);

    let item_keys: Vec<i64> = (0..4096).collect();
    let keys: Vec<i64> = (3840..4096).rev().collect();
    let choices = vec![3; keys.len()];
    let states = vec![2; item_keys.len()];
    smoke_cell("chosen_valid L", rounds, 50,
        || { black_box(hand::chosen_valid(black_box(&keys), black_box(&choices),
            black_box(&item_keys), black_box(&states))); },
        || { black_box(sol::chosen_valid(black_box(&keys), black_box(&choices),
            black_box(&item_keys), black_box(&states))); });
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
