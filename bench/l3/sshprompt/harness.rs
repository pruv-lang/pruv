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

fn encode(text: &str) -> String {
    encode_bytes(text.as_bytes())
}

fn enc<T: Bytes>(value: T) -> String {
    encode_bytes(value.u8s())
}

fn encode_bytes(text: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for byte in text.iter() {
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

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["T", chunk, password, tail] =>
                    enc($module::pty_tail(&decode(chunk), &decode(password), &decode(tail))),
                ["P", chunk, password, prompt] =>
                    enc($module::pty_prompt(&decode(chunk), &decode(password), &decode(prompt))),
                ["A", chunk, password, prompt, sent] =>
                    $module::pty_action(&decode(chunk), &decode(password), &decode(prompt), flag(sent)).to_string(),
                ["M", chunk, password, tail, seen] =>
                    i64::from($module::pty_marker(&decode(chunk), &decode(password), &decode(tail), flag(seen))).to_string(),
                ["F", auth, code] => $module::pty_failure(flag(auth), code.parse().unwrap()).to_string(),
                ["D", text] => i64::from($module::prompt_ends(&decode(text))).to_string(),
                ["E", script] => enc($module::encoded_command(&decode(script))),
                ["W", text] => i64::from($module::password_ok(&decode(text))).to_string(),
                ["K", text, count] =>
                    i64::from($module::key_line_ok(&decode(text), count.parse().unwrap())).to_string(),
                ["Y", line] => enc($module::key_write(&decode(line))),
                ["V", a, e, c, now, deadline] => $module::poll_verdict(
                    flag(a), flag(e), flag(c), now.parse().unwrap(), deadline.parse().unwrap()).to_string(),
                ["I", closed, timed, auth, exit, marker, failure] => $module::install_outcome(
                    flag(closed), flag(timed), flag(auth), exit.parse().unwrap(), flag(marker),
                    failure.parse().unwrap()).to_string(),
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
    let password = "hunter2";
    let mut chunk = String::new();
    while chunk.len() < 4000 {
        chunk.push_str("some output line with ");
        chunk.push_str(password);
        chunk.push_str(" inside\r\n");
    }
    let tail = "t".repeat(2048);
    let prompt = "p".repeat(256);
    let mut script = String::new();
    while script.len() < 20_000 {
        script.push_str("$x = Get-Item 'C:\\Users' | Select-Object Name\n");
    }
    smoke_cell("pty_step M", rounds, 2000,
        || {
            let (c, p, t, q) = (black_box(chunk.as_str()), black_box(password), black_box(tail.as_str()), black_box(prompt.as_str()));
            black_box(hand::pty_tail(c, p, t)); black_box(hand::pty_prompt(c, p, q));
            black_box(hand::pty_action(c, p, q, false)); black_box(hand::pty_marker(c, p, t, false));
        },
        || {
            let (c, p, t, q) = (black_box(chunk.as_str()), black_box(password), black_box(tail.as_str()), black_box(prompt.as_str()));
            black_box(sol::pty_tail(c, p, t)); black_box(sol::pty_prompt(c, p, q));
            black_box(sol::pty_action(c, p, q, false)); black_box(sol::pty_marker(c, p, t, false));
        });
    smoke_cell("encoded_command L", rounds, 100,
        || { black_box(hand::encoded_command(black_box(script.as_str()))); },
        || { black_box(sol::encoded_command(black_box(script.as_str()))); });
    smoke_cell("install_outcome tiny", rounds, 2_000_000,
        || { black_box(hand::install_outcome(black_box(false), black_box(false), black_box(false), black_box(0), black_box(true), black_box(0))); },
        || { black_box(sol::install_outcome(black_box(false), black_box(false), black_box(false), black_box(0), black_box(true), black_box(0))); });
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
