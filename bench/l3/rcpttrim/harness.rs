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
                ["T", state, result_null, parse_ok] => {
                    let state = decode(state);
                    let code = $module::receipt_code(&state, flag(result_null), flag(parse_ok));
                    assert_eq!(code / 2, $module::state_code(&state));
                    code.to_string()
                }
                ["R", request_id, hash] => $module::row_size(&decode(request_id), &decode(hash)).to_string(),
                ["E", at, size, count0, bytes0, now, current] => {
                    let plan = $module::evict_plan(&ints(at), &ints(size), count0.parse().unwrap(), bytes0.parse().unwrap(), now.parse().unwrap());
                    let write = $module::dropped_update(plan.dropped_at, current.parse().unwrap());
                    format!("{},{},{},{}", plan.drop_n, plan.new_count, plan.new_bytes, write)
                }
                ["D", text] => $module::dropped_value(&decode(text)).to_string(),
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
    let rows = |n: usize| -> (Vec<i64>, Vec<i64>) {
        ((0..n as i64).map(|i| 1_700_000_000_000 + i).collect(), (0..n).map(|i| 100 + (i % 7) as i64).collect())
    };
    let now = 1_700_000_100_000i64;
    let (at_l, size_l) = rows(200_000);
    smoke_cell("evict_plan L (200000 rows)", rounds, 20,
        || { black_box(hand::evict_plan(black_box(&at_l), black_box(&size_l), black_box(200_000), black_box(30_000_000), black_box(now))); },
        || { black_box(sol::evict_plan(black_box(&at_l), black_box(&size_l), black_box(200_000), black_box(30_000_000), black_box(now))); });
    let (at_m, size_m) = rows(12_000);
    smoke_cell("evict_plan M (12000 rows)", rounds, 2_000,
        || { black_box(hand::evict_plan(black_box(&at_m), black_box(&size_m), black_box(12_000), black_box(1_500_000), black_box(now))); },
        || { black_box(sol::evict_plan(black_box(&at_m), black_box(&size_m), black_box(12_000), black_box(1_500_000), black_box(now))); });
    let request_id = "\u{1F600}".repeat(1024);
    let hash = "a\u{e9}\u{6f22}\u{1F600}".repeat(16);
    smoke_cell("row_size M (4 KB request id)", rounds, 100_000,
        || { black_box(hand::row_size(black_box(request_id.as_str()), black_box(hash.as_str()))); },
        || { black_box(sol::row_size(black_box(request_id.as_str()), black_box(hash.as_str()))); });
    smoke_cell("state_code/dropped_update tiny", rounds, 2_000_000,
        || {
            black_box(hand::state_code(black_box("processing")));
            black_box(hand::dropped_update(black_box(1_700_000_000_000), black_box(1_699_999_999_999)));
        },
        || {
            black_box(sol::state_code(black_box("processing")));
            black_box(sol::dropped_update(black_box(1_700_000_000_000), black_box(1_699_999_999_999)));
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
