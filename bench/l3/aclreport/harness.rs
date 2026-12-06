#![allow(dead_code, unused_imports, unused_variables, non_snake_case)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(acl_hand_only))]
#[path = "@SOL@"]
mod sol;

use std::{fs, hint::black_box, process::ExitCode, time::Instant};

fn unhex(word: &str) -> String {
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

trait OutputText {
    fn bytes(&self) -> &[u8];
}
impl OutputText for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}
@LLVM_TEXT@

fn hex(text: &[u8]) -> String {
    use std::fmt::Write;
    if text.is_empty() { return "-".into(); }
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text { write!(&mut out, "{byte:02x}").unwrap(); }
    out
}

fn n(word: &str) -> i64 { word.parse().unwrap() }

macro_rules! evaluator {
    ($eval:ident, $module:ident) => {
        fn $eval(fields: &[&str]) -> String {
            match fields {
                ["acl", raw, mask] => $module::judge_acl(&unhex(raw), n(mask)).to_string(),
                ["optional", kind, units, max] =>
                    $module::optional_text(n(kind), n(units), n(max)).to_string(),
                ["plain", raw] =>
                    i64::from($module::session_id_plain_ok(&unhex(raw))).to_string(),
                ["session", flag, raw, link] =>
                    i64::from($module::session_id_ok(n(flag) != 0, &unhex(raw), n(link) != 0)).to_string(),
                ["line_id", flag, raw] =>
                    i64::from($module::line_id_ok(n(flag) != 0, &unhex(raw))).to_string(),
                ["line", raw] => hex($module::line_clean(&unhex(raw)).bytes()),
                ["socket", a, b, limit] => $module::socket_choice(n(a), n(b), n(limit)).to_string(),
                _ => panic!("invalid case: {fields:?}"),
            }
        }
    };
}
evaluator!(eval_hand, hand);
#[cfg(not(acl_hand_only))]
evaluator!(eval_pruv, sol);

fn compare(path: &str, evaluate: fn(&[&str]) -> String) -> ExitCode {
    let mut cases = 0;
    let mut mismatches = 0;
    for row in fs::read_to_string(path).unwrap().lines() {
        let mut fields: Vec<_> = row.split_ascii_whitespace().collect();
        let expected = fields.pop().unwrap();
        let actual = evaluate(&fields);
        cases += 1;
        if actual != expected {
            mismatches += 1;
            if mismatches <= 3 {
                eprintln!("case {cases} ({}): expected {expected:.100} ({} bytes), got {actual:.100} ({} bytes)",
                    fields[0], expected.len(), actual.len());
            }
        }
    }
    println!("{cases} cases, {mismatches} mismatches");
    ExitCode::from(u8::from(mismatches != 0))
}

fn measure(reps: usize, f: &mut impl FnMut(usize) -> i64) -> u128 {
    let start = Instant::now();
    for i in 0..reps { black_box(f(i)); }
    start.elapsed().as_nanos()
}

fn cell(name: &str, rounds: usize, reps: usize, mut hand: impl FnMut(usize) -> i64,
        mut pruv: impl FnMut(usize) -> i64) {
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
    let calls = (rounds * reps) as f64;
    println!("{name}: hand {:.3} ns, Pruv {:.3} ns, {:.3}x",
        h as f64 / calls, p as f64 / calls, p as f64 / h as f64);
}

#[cfg(not(acl_hand_only))]
fn smoke(rounds: usize) {
    let mut report = String::from("USER S-1-5-21\nOWNER S-1-5-21\n");
    for i in 0..4096 {
        let sid = ["S-1-5-21", "S-1-5-18", "S-1-5-32-544", "S-1-3-0", "S-1-5-99"][i % 5];
        let rights = ["2", "-1", "2147483648", "+12abc", "0"][i % 5];
        report.push_str(&format!("ACE {sid} Allow {rights} 1\n"));
    }
    report.push_str("END");
    cell("judge_acl L (4096 ACE)", rounds, 150,
        |_| hand::judge_acl(black_box(&report), black_box(-1)),
        |_| sol::judge_acl(black_box(&report), black_box(-1)));
    cell("socket_choice tiny", rounds, 2_000_000,
        |i| hand::socket_choice(black_box(103 + (i % 2) as i64), black_box(104), black_box(103)),
        |i| sol::socket_choice(black_box(103 + (i % 2) as i64), black_box(104), black_box(103)));
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, path] if mode == "hand" => compare(path, eval_hand),
        #[cfg(not(acl_hand_only))]
        [mode, path] if mode == "pruv" => compare(path, eval_pruv),
        #[cfg(not(acl_hand_only))]
        [mode, rounds] if mode == "perf" => {
            smoke(rounds.parse().unwrap());
            ExitCode::SUCCESS
        }
        _ => panic!("expected hand/pruv CASE_FILE or perf ROUNDS"),
    }
}
