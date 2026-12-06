#[path = "@HAND@"]
#[allow(dead_code)]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
#[allow(dead_code)]
mod sol;

use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

fn decode(word: &str) -> String {
    let hex = word.strip_prefix('x').unwrap();
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

// Pruv String results are String on rs/rust and PruvOwned<u8> on rs/llvm (run.py fills @OUTIMPL@ for llvm).
trait Bytes { fn u8s(&self) -> &[u8]; }
impl Bytes for String { fn u8s(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn enc<T: Bytes>(value: T) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for byte in value.u8s().iter() {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn flag(word: &str) -> bool {
    match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag"),
    }
}

// "-" is an empty list.
fn ints(word: &str) -> Vec<i64> {
    if word == "-" {
        return Vec::new();
    }
    word.split(',').map(|w| w.parse().unwrap()).collect()
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["K", a, b, c] => $module::known_verdict(flag(a), flag(b), flag(c)).to_string(),
                ["P", a, b, c, d, e, f, g, h] => $module::switch_precheck(flag(a), flag(b), flag(c), flag(d), flag(e), flag(f), flag(g), flag(h)).to_string(),
                ["R", a, b, c, d, e, paint, g, h, i, j] => {
                    let v = $module::run_verdict(flag(a), flag(b), flag(c), flag(d), flag(e), paint.parse().unwrap(), flag(g), flag(h), flag(i), flag(j));
                    format!("{},{},{},{},{}", v.outcome, v.notice, u8::from(v.discard), u8::from(v.unlock), u8::from(v.announced))
                }
                ["S", outcome, cancelled] => $module::settle(outcome.parse().unwrap(), flag(cancelled)).to_string(),
                ["W", events] => $module::paint_first(&ints(events)).to_string(),
                ["C", wait, limit] => $module::wait_clamp(wait.parse().unwrap(), limit.parse().unwrap()).to_string(),
                ["T", spawned, wait, paint] => $module::reported_state(flag(spawned), wait.parse().unwrap(), paint.parse().unwrap()).to_string(),
                _ => panic!("invalid wire input"),
            }
        }
    };
}
lane!(hand, eval_hand);
#[cfg(not(hand_only))]
lane!(sol, eval_pruv);

fn preview(s: &str) -> &str {
    &s[..s.floor_char_boundary(120)]
}

fn compare(path: &str, evaluate: fn(&[&str]) -> String) -> ExitCode {
    let data = fs::read_to_string(path).unwrap();
    let mut cases = 0;
    let mut mismatches = 0;
    for (index, line) in data.lines().enumerate() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        let (expected, input) = fields.split_last().unwrap();
        let actual = evaluate(input);
        cases += 1;
        if &actual != expected {
            mismatches += 1;
            if mismatches <= 3 {
                eprintln!("case {} ({}): expected {}, got {}", index + 1, input[0],
                    preview(expected), preview(&actual));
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

#[cfg(not(hand_only))]
fn smoke(rounds: usize) {
    let mut events = vec![5i64; 100_000];
    events[99_999] = 7;
    smoke_cell("paint_first L (100000 events, decided last)", rounds, 2_000,
        || { black_box(hand::paint_first(black_box(&events))); },
        || { black_box(sol::paint_first(black_box(&events))); });
    smoke_cell("run_verdict tiny (switched path)", rounds, 5_000_000,
        || { let v = hand::run_verdict(black_box(true), black_box(true), black_box(true), black_box(true), black_box(true), black_box(0), black_box(true), black_box(true), black_box(true), black_box(true)); black_box((v.outcome, v.notice, v.discard, v.unlock, v.announced)); },
        || { let v = sol::run_verdict(black_box(true), black_box(true), black_box(true), black_box(true), black_box(true), black_box(0), black_box(true), black_box(true), black_box(true), black_box(true)); black_box((v.outcome, v.notice, v.discard, v.unlock, v.announced)); });
    smoke_cell("switch_precheck tiny (start path)", rounds, 5_000_000,
        || { black_box(hand::switch_precheck(black_box(true), black_box(true), black_box(true), black_box(false), black_box(true), black_box(true), black_box(false), black_box(false))); },
        || { black_box(sol::switch_precheck(black_box(true), black_box(true), black_box(true), black_box(false), black_box(true), black_box(true), black_box(false), black_box(false))); });
    smoke_cell("wait_clamp / reported_state tiny", rounds, 5_000_000,
        || {
            black_box(hand::wait_clamp(black_box(60_000), black_box(5_000)));
            black_box(hand::reported_state(black_box(true), black_box(100), black_box(2)));
        },
        || {
            black_box(sol::wait_clamp(black_box(60_000), black_box(5_000)));
            black_box(sol::reported_state(black_box(true), black_box(100), black_box(2)));
        });
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().collect();
    match args.as_slice() {
        [_, lane, path] if lane == "hand" => compare(path, eval_hand),
        #[cfg(not(hand_only))]
        [_, lane, path] if lane == "pruv" => compare(path, eval_pruv),
        #[cfg(not(hand_only))]
        [_, lane, rounds] if lane == "perf" => {
            smoke(rounds.parse().unwrap());
            ExitCode::SUCCESS
        }
        _ => panic!("expected hand/pruv CASES or perf ROUNDS"),
    }
}
