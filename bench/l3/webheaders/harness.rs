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

fn unhex(word: &str) -> String {
    if word == "-" { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

trait CookieText {
    fn text_bytes(&self) -> &[u8];
}

impl CookieText for String {
    fn text_bytes(&self) -> &[u8] { self.as_bytes() }
}

@LLVM_TEXT@

fn hex(text: &[u8]) -> String {
    use std::fmt::Write;
    if text.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in text { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn words(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["dup", raw, names] =>
                    $module::header_dup(&unhex(raw), &unhex(names)).to_string(),
                ["verdict", raw, names] =>
                    $module::header_verdict(&unhex(raw), &unhex(names)).to_string(),
                ["one", raw, name] => {
                    let (code, off, len) = $module::header_one(&unhex(raw), &unhex(name));
                    format!("{code},{off},{len}")
                }
                ["ws", raw] => words($module::ws_protocols(&unhex(raw)).as_slice()),
                ["cookies", raw] => words($module::parse_cookies(&unhex(raw)).as_slice()),
                ["pct", raw] => words($module::pct_decode(&unhex(raw)).as_slice()),
                ["policy", ssh, dev, pkg] =>
                    $module::cookie_policy(flag(ssh), flag(dev), flag(pkg)).to_string(),
                ["set", name, value, max_flag, age, clear, secure] =>
                    hex($module::set_cookie_text(&unhex(name), &unhex(value),
                        flag(max_flag), number(age), flag(clear), flag(secure)).text_bytes()),
                ["expiry", mode] => $module::expiry_ms(number(mode)).to_string(),
                ["expired", has, expires, now] =>
                    u8::from($module::web_expired(flag(has), number(expires), number(now))).to_string(),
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
                eprintln!("case {} ({}): expected {:.160}, got {:.160}", index + 1, input[0], expected, actual);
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
    let calls = (rounds * repetitions) as f64;
    println!("smoke {name}: {:.3}x Pruv/hand ({:.2} vs {:.2} ns/call)",
        p as f64 / h as f64, p as f64 / calls, h as f64 / calls);
}

fn smoke(rounds: usize) {
    let names = "host\norigin\ncookie\nlair-device-key\nlair-remote-version\nx-lair-web-csrf\nx-lair-web\nsec-websocket-protocol";
    let mut raw = String::new();
    for i in 0..384 {
        use std::fmt::Write;
        writeln!(raw, "x-extra-{i}\n  a moderately long value  ").unwrap();
    }
    raw.push_str("HoSt\n example.test \nOrigin\n https://example.test \nHost\n example.test \n");
    let cookie = (0..100).map(|i| format!(" k{i} = {} ", "%C3%A9abc%20".repeat(16)))
        .collect::<Vec<_>>().join(";");
    macro_rules! cell {
        ($function:ident, $size:literal, $reps:literal, $facts:expr, $($arg:ident),+) => {
            smoke_cell(concat!(stringify!($function), " ", $size), rounds, $reps,
                || { let ($($arg,)+) = black_box($facts); black_box(hand::$function($($arg),+)); },
                || { let ($($arg,)+) = black_box($facts); black_box(sol::$function($($arg),+)); });
        };
    }
    cell!(parse_cookies, "L", 600, (cookie.as_str(),), text);
    cell!(header_dup, "M", 1500, (raw.as_str(), names), headers, names);
    cell!(header_one, "M", 3000, (raw.as_str(), "origin"), headers, name);
    cell!(cookie_policy, "tiny", 10_000_000, (false, true, false), ssh, dev, pkg);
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
