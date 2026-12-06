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

fn ints(word: &str) -> Vec<i64> {
    word.split(',').map(|v| v.parse().unwrap()).collect()
}

#[cfg(piece_rule)]
macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["A", before, line] => enc($module::rule_append_text(&decode(before), &decode(line))),
                ["P", text] => enc($module::rule_line(&decode(text))),
                ["K", e, p] => $module::rule_scan_pick(&ints(e), &ints(p)).to_string(),
                ["W", i, w, c] => $module::rule_write_verdict(flag(i), flag(w), flag(c)).to_string(),
                _ => panic!("invalid wire input"),
            }
        }
    };
}

#[cfg(piece_folder)]
macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["LI", c, rt, ra, r, pg, pt, pa, p, qg, qt, q] => $module::list_input_verdict(flag(c), flag(rt), flag(ra),
                    &decode(r), flag(pg), flag(pt), flag(pa), &decode(p), flag(qg), flag(qt), &decode(q)).to_string(),
                ["LO", c, t, a, v, sr, sg, lg, lr, f] => $module::locate_verdict(flag(c), flag(t), flag(a), &decode(v),
                    flag(sr), flag(sg), flag(lg), flag(lr), flag(f)).to_string(),
                ["IN", b, w, p] => $module::inside_verdict(flag(b), flag(w), flag(p)).to_string(),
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

#[cfg(all(piece_rule, not(hand_only)))]
fn smoke(rounds: usize) {
    let big = "a".repeat(1 << 20) + "\r\n";
    let mid = "x".repeat(40000);
    let line = "- remember this rule";
    smoke_cell("rule_append_text L", rounds, 200,
        || { black_box(hand::rule_append_text(black_box(big.as_str()), black_box(line))); },
        || { black_box(sol::rule_append_text(black_box(big.as_str()), black_box(line))); });
    smoke_cell("rule_append_text M", rounds, 5000,
        || { black_box(hand::rule_append_text(black_box(mid.as_str()), black_box(line))); },
        || { black_box(sol::rule_append_text(black_box(mid.as_str()), black_box(line))); });
    let (e, p) = ([0i64, 1], [0i64, 0]);
    smoke_cell("rule_scan_pick tiny", rounds, 2_000_000,
        || { black_box(hand::rule_scan_pick(black_box(&e), black_box(&p))); },
        || { black_box(sol::rule_scan_pick(black_box(&e), black_box(&p))); });
    smoke_cell("rule_write_verdict tiny", rounds, 2_000_000,
        || { black_box(hand::rule_write_verdict(black_box(true), black_box(true), black_box(false))); },
        || { black_box(sol::rule_write_verdict(black_box(true), black_box(true), black_box(false))); });
}

#[cfg(all(piece_folder, not(hand_only)))]
fn smoke(rounds: usize) {
    let path = "/".to_string() + &"😀".repeat(16383) + "a";
    smoke_cell("list_input_verdict M", rounds, 2000,
        || { black_box(hand::list_input_verdict(black_box(false), true, true, "/r", true, true, true, black_box(path.as_str()), true, true, "q")); },
        || { black_box(sol::list_input_verdict(black_box(false), true, true, "/r", true, true, true, black_box(path.as_str()), true, true, "q")); });
    smoke_cell("locate_verdict tiny", rounds, 2_000_000,
        || { black_box(hand::locate_verdict(black_box(false), true, true, black_box("/a/b"), false, false, false, false, true)); },
        || { black_box(sol::locate_verdict(black_box(false), true, true, black_box("/a/b"), false, false, false, false, true)); });
    smoke_cell("inside_verdict tiny", rounds, 2_000_000,
        || { black_box(hand::inside_verdict(black_box(true), black_box(false), black_box(true))); },
        || { black_box(sol::inside_verdict(black_box(true), black_box(false), black_box(true))); });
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
