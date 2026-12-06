#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::{env, fmt::Write, fs, hint::black_box, process::ExitCode, time::Instant};

fn number<T: std::str::FromStr>(word: &str) -> T {
    word.parse().ok().expect("invalid number")
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["S", now_null, pid_exists, recorded_null, equal] =>
                    $module::same_process(number(now_null), number(pid_exists), number(recorded_null), number(equal)).to_string(),
                ["T", group, left] =>
                    $module::merge_tree(number(group), number(left)).to_string(),
                ["P", pid, platform, state, owned, owned_ok, has_job, job_verdict, sent, waited, again, killed] =>
                    $module::terminate_plan(number(pid), number(platform), number(state), number(owned),
                        number(owned_ok), number(has_job), number(job_verdict), number(sent), number(waited),
                        number(again), number(killed)).to_string(),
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
            smoke_cell(concat!("L ", stringify!($function), " tiny"), rounds, 1_000_000,
                || { let ($($arg,)+) = black_box($facts); black_box(hand::$function($($arg),+)); },
                || { let ($($arg,)+) = black_box($facts); black_box(sol::$function($($arg),+)); });
        };
    }
    cell!(same_process, (1, 0, 1, 0), now_null, pid_exists, recorded_null, equal);
    cell!(merge_tree, (2, -1), group, left);
    cell!(terminate_plan, (1, 0, 3, 1, 1, 0, 3, 0, 0, 3, 1),
        pid, platform, state, owned, owned_ok, has_job, job_verdict, sent, waited, again, killed);

    let mut seed = 2026_u32;
    let mut draw = |limit| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        i64::from((seed >> 8) % limit)
    };
    let mut text = String::new();
    for _ in 0..100_000_usize {
        write!(&mut text, "{}", draw(3) - 1).unwrap();
        for limit in [2, 5, 2, 2, 2, 4, 3, 2, 5, 2] {
            write!(&mut text, " {}", draw(limit)).unwrap();
        }
        text.push('\n');
    }
    let rows: Vec<[i64; 11]> = text.lines().map(|line| {
        let mut fields = line.split_ascii_whitespace();
        std::array::from_fn(|_| number(fields.next().unwrap()))
    }).collect();
    macro_rules! batch {
        ($module:ident) => {
            || {
                for &[pid, platform, state, owned, owned_ok, has_job, job_verdict, sent, waited, again, killed]
                    in black_box(&rows)
                {
                    black_box($module::terminate_plan(pid, platform, state, owned, owned_ok,
                        has_job, job_verdict, sent, waited, again, killed));
                }
            }
        };
    }
    smoke_cell("M terminate_plan 100k rows", rounds, 10, batch!(hand), batch!(sol));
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
