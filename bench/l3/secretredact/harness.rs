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

trait OwnedText {
    fn into_text(self) -> String;
    fn byte_len(&self) -> usize;
}

impl OwnedText for String {
    fn into_text(self) -> String {
        self
    }
    fn byte_len(&self) -> usize {
        self.len()
    }
}

@LLVM_OWNED_TEXT@

fn lens(word: &str) -> Vec<i64> {
    if word == "-" { Vec::new() } else { word.split(',').map(number).collect() }
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["R", text, joined, l] =>
                    $module::redact(&decode(text), &decode(joined), &lens(l)).into_text(),
                ["W", text, cj, cl, rj, rl] => {
                    let once = $module::redact(&decode(text), &decode(cj), &lens(cl)).into_text();
                    $module::redact(&once, &decode(rj), &lens(rl)).into_text()
                }
                ["K", units] => (if $module::keep_secret(number(units)) { "1" } else { "0" }).to_string(),
                ["V", values, unknown] =>
                    $module::redact_verdict(flag(values), flag(unknown)).to_string(),
                ["N", current, recent, unknown] =>
                    $module::network_verdict(flag(current), flag(recent), flag(unknown)).to_string(),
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
    // Long text with many overlapping short secrets (L) and few secrets in long text (M).
    let l_values: Vec<String> = (0..64).map(|i| format!("{}{}", "ab".repeat(2 + i % 3), i % 7)).collect();
    let l_joined: String = l_values.concat();
    let l_lens: Vec<i64> = l_values.iter().map(|v| v.len() as i64).collect();
    let l_text: String = (0..20_000).map(|i| ["ab", "aba", "abab1", "x", "ababab3", "abab"][i % 6]).collect();
    smoke_cell("redact L", rounds, 200,
        || { black_box(hand::redact(black_box(l_text.as_str()), black_box(l_joined.as_str()), black_box(&l_lens)).byte_len()); },
        || { black_box(sol::redact(black_box(l_text.as_str()), black_box(l_joined.as_str()), black_box(&l_lens)).byte_len()); });
    let m_values = ["hunter2-secret", "tok_9f8e7d6c5b4a", "otp123456"];
    let m_joined: String = m_values.concat();
    let m_lens: Vec<i64> = m_values.iter().map(|v| v.len() as i64).collect();
    let m_text: String = (0..4_000).map(|i| if i % 97 == 0 { "tok_9f8e7d6c5b4a " } else { "lorem ipsum dolor sit amet " }).collect();
    smoke_cell("redact M", rounds, 2_000,
        || { black_box(hand::redact(black_box(m_text.as_str()), black_box(m_joined.as_str()), black_box(&m_lens)).byte_len()); },
        || { black_box(sol::redact(black_box(m_text.as_str()), black_box(m_joined.as_str()), black_box(&m_lens)).byte_len()); });
    // Tiny cells, smoke only (LMAPJE-P1): looped inside the timer.
    smoke_cell("keep_secret tiny", rounds, 2_000_000,
        || { black_box(hand::keep_secret(black_box(3))); },
        || { black_box(sol::keep_secret(black_box(3))); });
    smoke_cell("redact_verdict tiny", rounds, 2_000_000,
        || { black_box(hand::redact_verdict(black_box(true), black_box(false))); },
        || { black_box(sol::redact_verdict(black_box(true), black_box(false))); });
    smoke_cell("network_verdict tiny", rounds, 2_000_000,
        || { black_box(hand::network_verdict(black_box(true), black_box(true), black_box(false))); },
        || { black_box(sol::network_verdict(black_box(true), black_box(true), black_box(false))); });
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
