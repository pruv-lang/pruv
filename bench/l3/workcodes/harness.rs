#[cfg_attr(pruv, path = "@SOL@")]
#[cfg_attr(not(pruv), path = "@HAND@")]
mod implementation;
#[cfg(pruv)]
#[path = "@HAND@"]
mod hand;

fn text(token: &str) -> String {
    let hex = token.strip_prefix('s').unwrap();
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn flag(token: &str) -> bool {
    match token {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {token}"),
    }
}

fn case_result(line: &str) -> i64 {
    let tokens: Vec<_> = line.split_ascii_whitespace().collect();
    match tokens.as_slice() {
        ["code_of", table, name] => implementation::code_of(table.parse().unwrap(), &text(name)),
        ["error_code_of", abort, engine, eng, code, key, problem, fallback] => {
            implementation::error_code_of(flag(abort), flag(engine), &text(eng),
                &text(code), &text(key), &text(problem), fallback.parse().unwrap())
        }
        ["outcome_of", code] => implementation::outcome_of(&text(code)),
        ["item_kind_of", kind] => implementation::item_kind_of(&text(kind)),
        ["memory_tool_code", tool] => implementation::memory_tool_code(&text(tool)),
        ["memory_app_code", app] => implementation::memory_app_code(&text(app)),
        ["memory_origin_of", object, tool, app, display, section] => {
            implementation::memory_origin_of(flag(object), &text(tool), &text(app),
                flag(display), flag(section))
        }
        ["rule_action_known", name] => i64::from(implementation::rule_action_known(&text(name))),
        ["rule_tool_known", name] => i64::from(implementation::rule_tool_known(&text(name))),
        _ => panic!("invalid case"),
    }
}

#[cfg(pruv)]
fn measure<T>(label: &str, inputs: &[T], rounds: usize,
              hand: impl Fn(&T) -> i64, pruv: impl Fn(&T) -> i64) {
    use std::{hint::black_box, time::Instant};
    let sample = |evaluate: &dyn Fn(&T) -> i64| {
        let start = Instant::now();
        let checksum: i64 = black_box(inputs).iter().map(evaluate).sum();
        (start.elapsed().as_nanos() as f64, black_box(checksum))
    };
    let mut hand_times = Vec::with_capacity(rounds);
    let mut pruv_times = Vec::with_capacity(rounds);
    for round in 0..rounds {
        let (h, p) = if round % 2 == 0 {
            (sample(&hand), sample(&pruv))
        } else {
            let p = sample(&pruv);
            (sample(&hand), p)
        };
        assert_eq!(h.1, p.1, "{label}, round {round}");
        hand_times.push(h.0);
        pruv_times.push(p.0);
    }
    let median = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        (times[(rounds - 1) / 2] + times[rounds / 2]) / (2.0 * inputs.len() as f64)
    };
    let hand_ns = median(hand_times);
    let pruv_ns = median(pruv_times);
    println!("{label} smoke: hand {hand_ns:.2} ns/call, Pruv {pruv_ns:.2} ns/call, {:.3}x",
        pruv_ns / hand_ns);
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    assert!(rounds > 0);
    let keys: [&[&str]; 3] = [
        &["no-workspace", "broad-scope-consent", "broad-scope-ai", "folder-missing"],
        &["wireWork.folder.trustRequired", "wireWork.folder.broadConsent", "wireWork.folder.broadAi",
          "wireWork.workspace.noneChosen", "wireRequests.service.projectLimit",
          "wireWork.engineImport.notFound", "wireWork.engineImport.sourceUnknown",
          "wireWork.engineImport.codexUnsupported", "wireWork.engineImport.grokExists",
          "wireWork.engineImport.grokLoadFailed", "wireWork.engineImport.timeout",
          "wireWork.engineImport.engineMissing", "wireWork.engineImport.readFailed",
          "wireWork.engineImport.busy", "wireWork.engineImport.folder"],
        &["not-found", "codex-unsupported", "grok-exists", "grok-load-failed", "timeout",
          "engine-missing", "read-failed"],
    ];
    let names: Vec<_> = (0..1_000_000usize).map(|i| {
        let table = i % keys.len();
        let names = keys[table];
        let name = if i % 10 < 7 {
            names[(i / keys.len()) % names.len()].to_owned()
        } else {
            format!("unknown-{i}")
        };
        (table as i64, name)
    }).collect();
    measure("code_of M", &names, rounds, |(table, name)| hand::code_of(*table, name),
        |(table, name)| implementation::code_of(*table, name));

    let tools = ["claude", "codex", "qwen", "gemini", "grok", "windsurf", "", "unknown"];
    let apps = ["chatgpt", "claude", "gemini", "copilot", "perplexity", "other", "", "unknown"];
    let origins: Vec<_> = (0..262_144usize).map(|i| {
        let bits = i.wrapping_mul(4051);
        (bits & 1 != 0, tools[(bits >> 1) % tools.len()], apps[(bits >> 4) % apps.len()],
         bits & 128 != 0, bits & 256 != 0)
    }).collect();
    measure("memory_origin_of L", &origins, rounds,
        |&(obj, tool, app, display, section)| hand::memory_origin_of(obj, tool, app, display, section),
        |&(obj, tool, app, display, section)| implementation::memory_origin_of(obj, tool, app, display, section));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_, mode, file] if mode == "cases" => {
            for line in std::fs::read_to_string(file).unwrap().lines() {
                println!("{}", case_result(line));
            }
        }
        #[cfg(pruv)]
        [_, mode, rounds] if mode == "perf" => perf(rounds.parse().unwrap()),
        _ => panic!("expected cases <file> or perf <rounds> with Pruv bindings"),
    }
}
