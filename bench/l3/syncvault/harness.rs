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
                ["K", object, n_integer, n, r, p, salt_string, salt_units] =>
                    $module::kdf_verdict(flag(object), flag(n_integer), number(n), number(r),
                        number(p), flag(salt_string), number(salt_units)).to_string(),
                ["M", n, r] => $module::scrypt_maxmem(number(n), number(r)).to_string(),
                ["V", id] => $module::vault_aad(&decode(id)).into_text(),
                ["A", vault, kind, file] =>
                    $module::file_aad(&decode(vault), &decode(kind), &decode(file)).into_text(),
                ["I", kind, id] => $module::item_name_text(&decode(kind), &decode(id)).into_text(),
                ["L", bytes, event] => $module::file_layout(number(bytes), number(event)).to_string(),
                ["R", reason] => $module::reason_code(&decode(reason)).to_string(),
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
    let id = "v".repeat(4096);
    let kind = "k".repeat(1024);
    let file = "f".repeat(4096);
    smoke_cell("vault_aad M", rounds, 100_000,
        || { black_box(hand::vault_aad(black_box(id.as_str())).byte_len()); },
        || { black_box(sol::vault_aad(black_box(id.as_str())).byte_len()); });
    smoke_cell("file_aad M", rounds, 100_000,
        || { black_box(hand::file_aad(black_box(id.as_str()), black_box(kind.as_str()), black_box(file.as_str())).byte_len()); },
        || { black_box(sol::file_aad(black_box(id.as_str()), black_box(kind.as_str()), black_box(file.as_str())).byte_len()); });
    smoke_cell("kdf_verdict tiny", rounds, 2_000_000,
        || { black_box(hand::kdf_verdict(true, true, black_box(16384), black_box(8), black_box(1), true, black_box(22))); },
        || { black_box(sol::kdf_verdict(true, true, black_box(16384), black_box(8), black_box(1), true, black_box(22))); });
    smoke_cell("file_layout tiny", rounds, 2_000_000,
        || { black_box(hand::file_layout(black_box(100), black_box(0))); },
        || { black_box(sol::file_layout(black_box(100), black_box(0))); });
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
