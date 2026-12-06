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

fn decode(word: &str) -> String {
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
            match fields {
                ["T", tool] => $module::tool_code(&decode(tool)).to_string(),
                ["K", kind] => $module::acp_kind_code(&decode(kind)).to_string(),
                ["B", mode, web, dim] =>
                    $module::boundary_code(number(mode), flag(web), number(dim)).to_string(),
                ["P", path] => $module::path_flags(&decode(path)).to_string(),
                ["E", text] => $module::acp_target_end(&decode(text)).to_string(),
                ["W", file, path] => $module::write_field_pick(number(file), number(path)).to_string(),
                ["J", mode, tool, shell, web, truncated, kind, path] => $module::judge_verdict(
                    number(mode), $module::tool_code(&decode(tool)), flag(shell), flag(web),
                    flag(truncated), number(kind), $module::path_flags(&decode(path)),
                ).to_string(),
                ["A", fields @ ..] if fields.len() == 6 => {
                    let [command, file, path, pattern, url, query] =
                        std::array::from_fn(|i| decode(fields[i]));
                    let selected = $module::acp_target_field(&command, &file, &path, &pattern, &url, &query);
                    let targets = ["", &command, &file, &path, &pattern, &url, &query];
                    let end = $module::acp_target_end(targets[usize::try_from(selected).unwrap()]);
                    format!("{selected},{end}")
                }
                ["C", index] => {
                    let values = [$module::max_command(), $module::max_failures(),
                        $module::max_failure_text(), $module::acp_target_max()];
                    values[number::<usize>(index)].to_string()
                }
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
                eprintln!("case {} ({}): expected {}, got {}", index + 1, input[0], expected, actual);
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
    println!("smoke {name}: {:.3}x Pruv/hand", p as f64 / h as f64);
}

fn smoke(rounds: usize) {
    macro_rules! verdict {
        ($module:ident) => {{
            let (mode, tool, shell, web, truncated, kind, path) =
                black_box((2, 6, false, false, false, 2, 0));
            black_box($module::judge_verdict(mode, tool, shell, web, truncated, kind, path));
        }};
    }
    smoke_cell("judge_verdict tiny", rounds, 1_000_000,
        || verdict!(hand), || verdict!(sol));

    let tools = ["", "read_file", "list_dir", "grep", "web_search", "web_fetch",
        "write", "search_replace", "run_terminal_command"];
    macro_rules! scan_tools {
        ($module:ident) => {{
            for _ in 0..4096 {
                for tool in tools {
                    black_box($module::tool_code(black_box(tool)));
                }
            }
        }};
    }
    smoke_cell("tool_code M", rounds, 1, || scan_tools!(hand), || scan_tools!(sol));

    for (name, text) in [("ASCII", "a".repeat(4096)), ("multibyte", "é한😀".repeat(1024))] {
        smoke_cell(&format!("acp_target_end M {name}"), rounds, 4096,
            || { black_box(hand::acp_target_end(black_box(text.as_str()))); },
            || { black_box(sol::acp_target_end(black_box(text.as_str()))); });
    }
    let path = format!("~{}%/file", "하위/directory/".repeat(256));
    smoke_cell("path_flags M", rounds, 4096,
        || { black_box(hand::path_flags(black_box(path.as_str()))); },
        || { black_box(sol::path_flags(black_box(path.as_str()))); });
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
