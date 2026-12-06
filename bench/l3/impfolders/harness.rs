#[path = "@HAND@"]
#[allow(dead_code)]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
#[allow(dead_code)]
mod sol;

use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

// Pruv Vec<i64> results are Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm (run.py fills @OUTIMPL@ for llvm).
trait Ints { fn i64s(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn i64s(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn list<T: Ints>(value: T) -> String {
    let words: Vec<String> = value.i64s().iter().map(|v| v.to_string()).collect();
    if words.is_empty() { "-".to_string() } else { words.join(",") }
}

fn flag(word: &str) -> bool {
    match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag"),
    }
}

fn ints(word: &str) -> Vec<i64> {
    if word == "-" { return Vec::new(); }
    word.split(',').map(|v| v.parse().unwrap()).collect()
}


macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["G", lair, known, ids] => list($module::group_plan(&ints(lair), &ints(known), &ints(ids))),
                ["I", slots, at_root, groups] => list($module::inspect_counts(&ints(slots), &ints(at_root), groups.parse().unwrap())),
                ["V", ap, del, same, used] => $module::session_verdict(flag(ap), flag(del), flag(same), flag(used)).to_string(),
                ["U", import_ms, turns] => $module::used_verdict(import_ms.parse().unwrap(), &ints(turns)).to_string(),
                ["K", reasons] => list($module::skip_rows(&ints(reasons))),
                ["T", repeated, known, has] => $module::item_verdict(flag(repeated), flag(known), flag(has)).to_string(),
                ["N", differs, project] => $module::link_verdict(flag(differs), flag(project)).to_string(),
                ["R", n] => $module::relocations_keep(n.parse().unwrap()).to_string(),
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
    let n = 200_000usize;
    let lair: Vec<i64> = vec![1; n];
    let known: Vec<i64> = (0..n).map(|i| i64::from(i % 97 != 0)).collect();
    let ids: Vec<i64> = (0..n).map(|i| ((i as i64) * 7919) % 5000).collect();
    smoke_cell("group_plan L", rounds, 20,
        || { black_box(hand::group_plan(black_box(&lair), black_box(&known), black_box(&ids))); },
        || { black_box(sol::group_plan(black_box(&lair), black_box(&known), black_box(&ids))); });
    let turns: Vec<i64> = (0..20_000).map(|i| i64::from(i % 50)).collect();
    smoke_cell("used_verdict M", rounds, 2000,
        || { black_box(hand::used_verdict(black_box(1_000_000), black_box(&turns))); },
        || { black_box(sol::used_verdict(black_box(1_000_000), black_box(&turns))); });
    let reasons: Vec<i64> = (0..50_000).map(|i| 1 + (i * 7 + i / 3) % 4).collect();
    smoke_cell("skip_rows M", rounds, 500,
        || { black_box(hand::skip_rows(black_box(&reasons))); },
        || { black_box(sol::skip_rows(black_box(&reasons))); });
    let slots: Vec<i64> = (0..50_000).map(|i| i % 500).collect();
    let at_root: Vec<i64> = (0..50_000).map(|i| i % 3 % 2).collect();
    smoke_cell("inspect_counts M", rounds, 500,
        || { black_box(hand::inspect_counts(black_box(&slots), black_box(&at_root), black_box(500))); },
        || { black_box(sol::inspect_counts(black_box(&slots), black_box(&at_root), black_box(500))); });
    smoke_cell("session_verdict tiny (smoke only)", rounds, 2_000_000,
        || { black_box(hand::session_verdict(black_box(false), black_box(false), black_box(false), black_box(true))); },
        || { black_box(sol::session_verdict(black_box(false), black_box(false), black_box(false), black_box(true))); });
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
