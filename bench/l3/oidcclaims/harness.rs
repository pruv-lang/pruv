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

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            let result = match fields {
                ["token", len, dots, alg, kid, kid_len] =>
                    $module::token_shape(number(len), number(dots), number(alg), number(kid), number(kid_len)),
                ["alphabet", text] => i64::from($module::segment_alphabet_ok(&unhex(text))),
                ["clean", email] => i64::from($module::email_clean(&unhex(email))),
                ["domain", email, domains] =>
                    i64::from($module::email_domain_ok(&unhex(email), &unhex(domains))),
                ["url", scheme, host, creds, allow] =>
                    $module::url_policy(number(scheme), &unhex(host), flag(creds), flag(allow)),
                ["claims", iss, aud_count, aud_has_client, azp_present, azp_eq, exp_kind, exp,
                 iat_kind, iat, now, nonce, sub, sub_len, email_string, email_len,
                 email, verified, restricted, domains] => {
                    let email = unhex(email);
                    let domains = unhex(domains);
                    $module::claims_verdict(flag(iss), number(aud_count), flag(aud_has_client),
                        flag(azp_present), flag(azp_eq), number(exp_kind), number(exp), number(iat_kind),
                        number(iat), number(now), flag(nonce), flag(sub), number(sub_len),
                        flag(email_string), number(email_len), $module::email_clean(&email),
                        flag(verified), flag(restricted), $module::email_domain_ok(&email, &domains))
                }
                _ => panic!("invalid case row"),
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
    let domains = (0..384).map(|i| format!("domain-{i:03}.test"))
        .collect::<Vec<_>>().join("\n");
    macro_rules! cell {
        ($function:ident, $size:literal, $reps:literal, $facts:expr, $($arg:ident),+) => {
            smoke_cell(concat!(stringify!($function), " ", $size), rounds, $reps,
                || { let ($($arg,)+) = black_box($facts); black_box(hand::$function($($arg),+)); },
                || { let ($($arg,)+) = black_box($facts); black_box(sol::$function($($arg),+)); });
        };
    }
    cell!(claims_verdict, "tiny", 10_000_000,
        (true, 1, true, false, false, 1, 1000, 1, 1000, 1000000, true,
         true, 7, true, 20, true, true, true, true),
        iss, aud, has, azp, azp_eq, exp_kind, exp, iat_kind, iat, now, nonce,
        sub, sub_len, email, email_len, clean, verified, restricted, listed);
    cell!(email_domain_ok, "M", 3000, ("person@DOMAIN-383.TEST", domains.as_str()), email, domains);
    cell!(token_shape, "tiny", 10_000_000, (128, 2, 1, 1, 200), len, dots, alg, kid, kid_len);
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
