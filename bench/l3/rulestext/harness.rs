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
                ["O", class, exec, temporary, participant, new_thread] =>
                    $module::delegate_offered(class.parse().unwrap(), flag(exec), flag(temporary), flag(participant), flag(new_thread)).to_string(),
                ["G", main, engine, invalid, tool, offered, codex, exec] =>
                    $module::rules_gate(flag(main), flag(engine), flag(invalid), flag(tool), flag(offered), flag(codex), flag(exec)).to_string(),
                ["R", codex, mode, research] => $module::read_refusal(flag(codex), mode.parse().unwrap(), flag(research)).to_string(),
                ["L", engine, model, effort, speed] => $module::target_label_parts(flag(engine), flag(model), flag(effort), flag(speed)).to_string(),
                ["P", ro, high, delegated, main, off, applies, notes, limited, workers, engines] =>
                    list($module::lines_plan(flag(ro), flag(high), delegated.parse().unwrap(), main.parse().unwrap(), off.parse().unwrap(),
                        flag(applies), notes.parse().unwrap(), flag(limited), workers.parse().unwrap(), engines.parse().unwrap())),
                ["W", uses, research, want, ro] => list($module::roles_with(&ints(uses), &ints(research), want.parse().unwrap(), flag(ro))),
                ["D", has, counts, model, effort, speed, main_model, main_effort] =>
                    list($module::delegated_plan(&ints(has), &ints(counts), &ints(model), &ints(effort), &ints(speed), flag(main_model), flag(main_effort))),
                ["M", labels, caps, modes] => list($module::merge_workers(&ints(labels), &ints(caps), &ints(modes))),
                ["E", allowed, bits, ro, write, exec] => list($module::engine_mode_lines(&ints(allowed), &ints(bits), flag(ro), flag(write), flag(exec))),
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
    smoke_cell("lines_plan M (smoke only)", rounds, 200_000,
        || { black_box(hand::lines_plan(black_box(false), black_box(false), black_box(5), black_box(2), black_box(1), black_box(true), black_box(3), black_box(true), black_box(2), black_box(4))); },
        || { black_box(sol::lines_plan(black_box(false), black_box(false), black_box(5), black_box(2), black_box(1), black_box(true), black_box(3), black_box(true), black_box(2), black_box(4))); });
    let labels: Vec<i64> = (0..1000).map(|i| (i * 7) % 20).collect();
    let caps: Vec<i64> = (0..1000).map(|i| i % 2).collect();
    let modes: Vec<i64> = (0..1000).map(|i| (i / 3) % 4).collect();
    smoke_cell("merge_workers L (1000 workers, ~40 groups)", rounds, 200,
        || { black_box(hand::merge_workers(black_box(&labels), black_box(&caps), black_box(&modes))); },
        || { black_box(sol::merge_workers(black_box(&labels), black_box(&caps), black_box(&modes))); });
    let uses: Vec<i64> = (0..50_000).map(|i| i % 3).collect();
    let research: Vec<i64> = (0..50_000).map(|i| i % 2).collect();
    smoke_cell("roles_with M", rounds, 500,
        || { black_box(hand::roles_with(black_box(&uses), black_box(&research), black_box(0), black_box(true))); },
        || { black_box(sol::roles_with(black_box(&uses), black_box(&research), black_box(0), black_box(true))); });
    smoke_cell("delegate_offered+rules_gate tiny (smoke only)", rounds, 2_000_000,
        || { let o = hand::delegate_offered(black_box(2), black_box(false), black_box(false), black_box(false), black_box(true)); black_box(hand::rules_gate(true, true, false, true, o != 0, true, false)); },
        || { let o = sol::delegate_offered(black_box(2), black_box(false), black_box(false), black_box(false), black_box(true)); black_box(sol::rules_gate(true, true, false, true, o != 0, true, false)); });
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
