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

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["R", text] => $module::reason_text(&decode(text)).into_text(),
                ["F", err, out] => $module::failed_reason(&decode(err), &decode(out)).into_text(),
                ["X", err, out] => $module::up_text_class(&decode(err), &decode(out)).to_string(),
                ["H", win32] => $module::denied_hint(flag(win32)).to_string(),
                ["T", launched, login, timed, closing] =>
                    (if $module::retry_up(flag(launched), flag(login), flag(timed), flag(closing)) { "1" } else { "0" }).to_string(),
                ["P", missing, running, closing] =>
                    $module::pre_verdict(flag(missing), flag(running), flag(closing)).to_string(),
                ["Q", running, closing] => $module::retry_verdict(flag(running), flag(closing)).to_string(),
                ["V", login, class, state, timed] =>
                    $module::final_verdict(flag(login), number(class), number(state), flag(timed)).to_string(),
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
    // M / L: long output with many urls (the cap cuts L early, M scans most of it).
    let m_text: String = (0..60).map(|i| if i % 3 == 0 { "see https://login.tailscale.com/a/abc123 now ".to_string() } else { format!("line {i} failed ") }).collect();
    smoke_cell("reason_text M", rounds, 200_000,
        || { black_box(hand::reason_text(black_box(m_text.as_str())).byte_len()); },
        || { black_box(sol::reason_text(black_box(m_text.as_str())).byte_len()); });
    let l_text: String = format!("{}{}", " ".repeat(50_000), "http://a b ".repeat(20_000));
    smoke_cell("reason_text L", rounds, 2_000,
        || { black_box(hand::reason_text(black_box(l_text.as_str())).byte_len()); },
        || { black_box(sol::reason_text(black_box(l_text.as_str())).byte_len()); });
    // up_text_class M: long err + out with no match (both scans run to the end).
    let err: String = "tailscale: some long failure line without the phrases\n".repeat(2_000);
    let out: String = "access  denied is not here, requires mentioning all non default flags\n".repeat(2_000);
    smoke_cell("up_text_class M", rounds, 200,
        || { black_box(hand::up_text_class(black_box(err.as_str()), black_box(out.as_str()))); },
        || { black_box(sol::up_text_class(black_box(err.as_str()), black_box(out.as_str()))); });
    // Tiny cell, smoke only (LMAPJE-P1): looped inside the timer.
    smoke_cell("final_verdict tiny", rounds, 2_000_000,
        || { black_box(hand::final_verdict(black_box(false), black_box(0), black_box(0), black_box(true))); },
        || { black_box(sol::final_verdict(black_box(false), black_box(0), black_box(0), black_box(true))); });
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
