#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

fn flag(word: &str) -> bool {
    match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {word}"),
    }
}

fn number<T: std::str::FromStr>(word: &str) -> T {
    word.parse().ok().expect("invalid number")
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["Q", has_id, known] =>
                    u8::from($module::pin_project(flag(has_id), flag(known))).to_string(),
                ["T", temporary, off, withdrawn, count] =>
                    $module::pin_stop(flag(temporary), flag(off), flag(withdrawn), number(count)).to_string(),
                ["R", pinned, state, version] =>
                    $module::restore_pick(flag(pinned), number(state), flag(version)).to_string(),
                ["I", found, scope] =>
                    $module::item_bucket(flag(found), number(scope)).to_string(),
                ["E", global, project, own] =>
                    $module::restore_end(number(global), number(project), number(own)).to_string(),
                ["X", has_id, known, temporary, off, withdrawn, global, project, own] => {
                    let keep = $module::pin_project(flag(has_id), flag(known));
                    let picked = if flag(temporary) || flag(off) {
                        0
                    } else {
                        number::<usize>(global) + number::<usize>(own)
                            + if keep { number(project) } else { 0 }
                    };
                    let stop = $module::pin_stop(flag(temporary), flag(off), flag(withdrawn), picked);
                    format!("{},{stop}", u8::from(keep))
                }
                ["W", pinned, state, version, items @ ..] => {
                    let pick = $module::restore_pick(flag(pinned), number(state), flag(version));
                    if pick != 3 {
                        return pick.to_string();
                    }
                    let mut counts = [0; 4];
                    assert_eq!(items.len() % 2, 0);
                    for item in items.chunks_exact(2) {
                        let bucket = $module::item_bucket(flag(item[0]), number(item[1]));
                        counts[usize::try_from(bucket).unwrap()] += 1;
                    }
                    let [_, global, own, project] = counts;
                    let end = $module::restore_end(global, project, own);
                    format!("{pick},{end},{global},{project},{own}")
                }
                _ => panic!("invalid case row"),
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
    cell!(pin_project, (true, true), has_id, known);
    cell!(pin_stop, (false, false, false, 1), temporary, off, withdrawn, picked);
    cell!(restore_pick, (false, 1, true), pinned, state, version);
    cell!(item_bucket, (true, 1), found, scope);
    cell!(restore_end, (1, 1, 0), global, project, own);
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
