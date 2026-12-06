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

@LLVM_TEXT@

fn encode(text: &[u8]) -> String {
    use std::fmt::Write;
    let mut wire = String::with_capacity(1 + text.len() * 2);
    wire.push('x');
    for byte in text {
        write!(wire, "{byte:02x}").unwrap();
    }
    wire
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
        fn $evaluate(fields: &[&str]) -> String {
            let number = |word: &str| word.parse::<i64>().unwrap();
            let result = match fields {
                ["S", text, code] => return encode($module::scrub(&decode(text), &decode(code)).as_bytes()),
                ["R", text, code] => return encode($module::redact(&decode(text), &decode(code)).as_bytes()),
                ["P", managed, allowed] => $module::policy_verdict(flag(managed), number(allowed)),
                ["B", previous] => $module::begin_attempt(number(previous)),
                ["A", previous, attempt] => i64::from($module::attempt_current(number(previous), number(attempt))),
                ["L", account] => i64::from($module::logged_in(number(account))),
                ["C", blocked, message, marker] => $module::cleanup_error_kind(
                    flag(blocked), &decode(message), &decode(marker)),
                ["Q", blocked, wire] => $module::prioritize_account_error(flag(blocked), flag(wire)),
                ["N", state] => $module::server_note_code(number(state)),
                ["X", aborted, current] => i64::from($module::login_cancelled(flag(aborted), flag(current))),
                _ => panic!("invalid case"),
            };
            result.to_string()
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
                eprintln!("case {} ({}) disagrees with oracle", index + 1, input[0]);
            }
        }
    }
    assert!(cases > 0);
    println!("{cases} cases, {mismatches} mismatches");
    ExitCode::from(u8::from(mismatches != 0))
}

fn measure(reps: usize, call: &mut impl FnMut()) -> u128 {
    let start = Instant::now();
    for _ in 0..reps { call(); }
    start.elapsed().as_nanos()
}

fn smoke_cell(label: &str, rounds: usize, reps: usize, mut hand: impl FnMut(), mut pruv: impl FnMut()) {
    hand();
    pruv();
    let (mut h, mut p) = (0, 0);
    for round in 0..rounds {
        if round % 2 == 0 {
            h += measure(reps, &mut hand);
            p += measure(reps, &mut pruv);
        } else {
            p += measure(reps, &mut pruv);
            h += measure(reps, &mut hand);
        }
    }
    println!("smoke {label}: {:.3}x Pruv/hand", p as f64 / h as f64);
}

fn smoke(rounds: usize) {
    let log = "prefixCODEsuffix CODECODE USER_CODE=A9_ https://auth.openai.com/path 한😀\n";
    let long = log.repeat(256);
    let medium = log.repeat(8);
    macro_rules! cell {
        ($label:literal, $entry:ident, $reps:expr, $($arg:expr),+) => {
            smoke_cell($label, rounds, $reps,
                || { black_box(hand::$entry($(black_box($arg)),+)); },
                || { black_box(sol::$entry($(black_box($arg)),+)); });
        };
    }
    cell!("scrub L", scrub, 500, long.as_str(), "CODE");
    cell!("redact M", redact, 10_000, medium.as_str(), "CODE");
    cell!("policy_verdict tiny", policy_verdict, 2_000_000, true, 1);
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
