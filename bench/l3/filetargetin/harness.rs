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

fn string(word: &str) -> Option<String> {
    word.starts_with('x').then(|| decode(word))
}

fn flag(word: &str) -> bool {
    match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {word}"),
    }
}

fn absolute(path: &str) -> bool {
    // The oracle uses node:path/posix on every platform.
    path.starts_with('/')
}

fn listed(lines: &str, text: Option<&str>) -> bool {
    text.is_some_and(|text| !lines.is_empty() && lines.split('\n').any(|line| line == text))
}

fn join_pools(groups: &[String]) -> String {
    groups.iter().filter(|s| !s.is_empty()).map(String::as_str).collect::<Vec<_>>().join("\n")
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> i64 {
            match fields {
                ["I", text] => i64::from($module::id_ok(&decode(text))),
                ["P", text, abs] => i64::from($module::path_ok(&decode(text), flag(abs))),
                ["F", pool, id] => $module::pool_find(&decode(pool), &decode(id)),
                ["W", obj, transfer, workspace, sid, tid, att, generated, image, reply, result,
                 delegation, has_workspace, foreign, root, exists, view, copy,
                 session_id, kept_id, turn_id, kept, turn_pool, steer, pending, excluded, queue,
                 generated_list, results, checkpoint] => {
                    let session = string(sid);
                    let turn = string(tid);
                    let attachment = string(att);
                    let workspace_ok = string(workspace)
                        .is_some_and(|p| $module::path_ok(&p, absolute(&p)));
                    let sid_ok = session.as_deref().is_some_and($module::id_ok);
                    let tid_state = if *tid == "-" {
                        0
                    } else if turn.as_deref().is_some_and($module::id_ok) {
                        1
                    } else {
                        2
                    };
                    let head = $module::target_head(
                        flag(obj), string(transfer).as_deref().is_some_and($module::id_ok),
                        *workspace != "-", workspace_ok, flag(has_workspace), sid_ok, tid_state,
                        session.is_some() && session == string(session_id),
                    );
                    let att_ok = attachment.as_deref().is_some_and($module::id_ok);
                    let has_att = *att != "-";
                    if head == 21 {
                        let found = attachment.as_deref()
                            .is_some_and(|id| $module::pool_find(&decode(kept), id) >= 0);
                        return 100 * head + $module::target_orphan(
                            session.is_some() && session == string(kept_id),
                            tid_state, has_att, att_ok, found,
                        );
                    }
                    if head != 20 {
                        return head;
                    }
                    let turn_found = turn.is_some() && turn == string(turn_id);
                    let pool = if turn_found {
                        join_pools(&[decode(turn_pool), decode(steer)])
                    } else {
                        join_pools(&[decode(pending), decode(excluded), decode(queue)])
                    };
                    let pool_found = attachment.as_deref()
                        .is_some_and(|id| $module::pool_find(&pool, id) >= 0);
                    let gen_found = turn_found
                        && listed(&decode(generated_list), string(generated).as_deref());
                    let result_path = string(result);
                    let result_found = turn_found && (listed(&decode(results), result_path.as_deref())
                        || decode(checkpoint).lines().any(|entry| {
                            let (kind, path) = entry.split_once(':').unwrap();
                            kind != "deleted" && Some(path) == result_path.as_deref()
                        }));
                    100 * head + $module::target_session(
                        tid_state, turn_found, *reply != "-", flag(delegation), has_att, att_ok,
                        pool_found, flag(foreign), *generated != "-", gen_found, flag(root),
                        *image != "-", flag(view) || flag(copy), flag(exists), result_found,
                    )
                }
                _ => panic!("invalid case row"),
            }
        }
    };
}

lane!(hand, eval_hand);
lane!(sol, eval_pruv);

fn compare(path: &str, evaluate: fn(&[&str]) -> i64) -> ExitCode {
    let data = fs::read_to_string(path).unwrap();
    let mut cases = 0;
    let mut mismatches = 0;
    for (index, line) in data.lines().enumerate() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        let (expected, input) = fields.split_last().unwrap();
        let expected = expected.parse::<i64>().unwrap();
        let actual = evaluate(input);
        cases += 1;
        if actual != expected {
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
    let platform = if cfg!(target_os = "linux") { "PC Linux" } else { env::consts::OS };
    println!("smoke, {platform} {name}: {:.3}x Pruv/hand", p as f64 / h as f64);
}

fn smoke(rounds: usize) {
    let uuid = |n| format!("aabbccdd-eeff-0123-4567-{n:012x}");
    let pool = (0..20_000).map(uuid).collect::<Vec<_>>().join("\n");
    let path = "/".to_owned() + &"a".repeat(32767);
    let id = uuid(1);
    for (name, needle) in [("absent", uuid(20_000)), ("last", uuid(19_999))] {
        smoke_cell(&format!("pool_find L {name}"), rounds, 50,
            || { black_box(hand::pool_find(black_box(&pool), black_box(&needle))); },
            || { black_box(sol::pool_find(black_box(&pool), black_box(&needle))); });
    }
    smoke_cell("path_ok M", rounds, 1000,
        || { black_box(hand::path_ok(black_box(&path), black_box(true))); },
        || { black_box(sol::path_ok(black_box(&path), black_box(true))); });
    smoke_cell("id_ok tiny", rounds, 250_000,
        || { black_box(hand::id_ok(black_box(&id))); },
        || { black_box(sol::id_ok(black_box(&id))); });
    let facts = (1, true, false, false, false, false, false, false, true, true, true, true, true, false, false);
    macro_rules! session {
        ($lane:ident) => {{
            let (tid, turn, rp, deleg, att, att_ok, pool, foreign, generated, gen_found,
                root, image, use_ok, exists, result) = black_box(facts);
            black_box($lane::target_session(tid, turn, rp, deleg, att, att_ok, pool,
                foreign, generated, gen_found, root, image, use_ok, exists, result));
        }};
    }
    smoke_cell("target_session tiny", rounds, 250_000, || session!(hand), || session!(sol));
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
