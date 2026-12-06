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
            let settings = |mode: &str| match mode {
                "0" => ($module::default_max(), $module::default_value(0),
                        $module::default_value(1), $module::default_value(2),
                        $module::default_value(3)),
                "1" => (4, 1999, 2048, 2999, 4096),
                _ => panic!("invalid options"),
            };
            match fields {
                ["D"] => {
                    let (max, idle, min, long_idle, long_at) = settings("0");
                    format!("{max},{idle},{min},{long_idle},{long_at}")
                }
                ["A", age] => $module::age_secs(number(age)).to_string(),
                ["L", timestamps @ ..] => {
                    let times: Vec<i64> = timestamps.iter().map(|word| number(word)).collect();
                    $module::evict_index(&times).to_string()
                }
                ["T", mode, mem, parked, age, p, fp, thread, r, revalidate, b, still] => {
                    let (_, idle, _, long_idle, long_at) = settings(mode);
                    let chosen = $module::idle_pick(number(mem), long_at, idle, long_idle);
                    let parked = number::<i64>(parked);
                    let age = number::<i64>(age);
                    let expires = $module::expiry(parked, chosen);
                    let code = $module::take_gate(number(p), number(fp), number(thread), parked + age,
                        expires, number(r), number(revalidate), number(b), number(still));
                    if code == 4 { format!("{code},{}", $module::age_secs(age)) }
                    else { code.to_string() }
                }
                ["P", mode, mem, now, p, r, b, closing, timestamps @ ..] => {
                    let (max, idle, min, long_idle, long_at) = settings(mode);
                    let closing = number(closing);
                    let mem = number(mem);
                    let code = $module::park_gate(number(p), number(r), number(b), mem, min, closing, max);
                    if code != 0 { return code.to_string(); }
                    let chosen = $module::idle_pick(mem, long_at, idle, long_idle);
                    let expires = $module::expiry(number(now), chosen);
                    let mut times: Vec<i64> = timestamps.iter().map(|word| number(word)).collect();
                    let count = $module::evict_count(times.len(), closing, max);
                    let mut indices: Vec<_> = (0..times.len()).collect();
                    let mut result = format!("{code},{chosen},{expires},{count}");
                    for _ in 0..count {
                        let index = $module::evict_index(&times);
                        times.remove(index);
                        result.push_str(&format!(",{}", indices.remove(index)));
                    }
                    result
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

fn smoke(rounds: usize, path: &str) {
    macro_rules! cell {
        ($function:ident, $facts:expr, $($arg:ident),+) => {
            smoke_cell(concat!(stringify!($function), " tiny"), rounds, 1_000_000,
                || { let ($($arg,)+) = black_box($facts); black_box(hand::$function($($arg),+)); },
                || { let ($($arg,)+) = black_box($facts); black_box(sol::$function($($arg),+)); });
        };
    }
    smoke_cell("default_max tiny", rounds, 1_000_000,
        || { black_box(hand::default_max()); }, || { black_box(sol::default_max()); });
    cell!(default_value, (2,), option);
    cell!(age_secs, (-1001,), age);
    cell!(take_gate, (1, 1, 1, 1200, 1500, 1, 1, 0, 1), p, fp, t, now, end, r, v, b, s);
    cell!(park_gate, (1, 1, 0, 2048, 2048, 1, 2), p, r, b, mem, min, closing, max);
    cell!(idle_pick, (4096, 4096, 1999, 2999), mem, long_at, idle, long_idle);
    cell!(evict_count, (4, 1, 3), kept, closing, max);
    let tiny = [3, 1, 1];
    cell!(evict_index, (&tiny[..],), values);
    cell!(expiry, (10000, 1999), now, idle);

    let cases = fs::read_to_string(path).unwrap();
    let mut large: Vec<i64> = cases.lines().find(|line| line.starts_with("L ")).unwrap()
        .split_ascii_whitespace().skip(1).map(number).collect();
    large.pop();
    smoke_cell("evict_index L", rounds, 5000,
        || { black_box(hand::evict_index(black_box(&large))); },
        || { black_box(sol::evict_index(black_box(&large))); });

    // One text workload, containing only take rows. Parse outside the timing cell
    // so the measured calls all enter take_gate with already-resolved host facts.
    let text = cases.lines().filter(|line| line.starts_with("T ")).take(1024)
        .collect::<Vec<_>>().join("\n");
    let facts: Vec<_> = text.lines().map(|line| {
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        let mode = number::<usize>(words[1]);
        let mem = number::<i64>(words[2]);
        let parked = number::<i64>(words[3]);
        let now = parked + number::<i64>(words[4]);
        let (long_at, idle, long_idle) =
            [(4294967296, 90000, 300000), (4096, 1999, 2999)][mode];
        let end = parked + if mem >= long_at { long_idle } else { idle };
        (number(words[5]), number(words[6]), number(words[7]), now, end,
         number(words[8]), number(words[9]), number(words[10]), number(words[11]))
    }).collect();
    macro_rules! take_rows {
        ($module:ident) => {
            for &(p, fp, t, now, end, r, v, b, s) in black_box(&facts) {
                black_box($module::take_gate(p, fp, t, now, end, r, v, b, s));
            }
        };
    }
    smoke_cell("take_gate M", rounds, 1000,
        || { take_rows!(hand); }, || { take_rows!(sol); });
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().collect();
    match args.as_slice() {
        [_, lane, path] if lane == "hand" => compare(path, eval_hand),
        [_, lane, path] if lane == "pruv" => compare(path, eval_pruv),
        [_, lane, rounds, path] if lane == "perf" => {
            smoke(rounds.parse().unwrap(), path);
            ExitCode::SUCCESS
        }
        _ => panic!("expected hand/pruv CASES or perf ROUNDS CASES"),
    }
}
