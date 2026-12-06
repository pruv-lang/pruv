#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

fn decode(word: &str) -> String {
    let hex = word.strip_prefix('x').unwrap();
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(text: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for byte in text.bytes() {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn reason(text: &str, plan: &[i64]) -> String {
    assert_eq!(plan.len(), 4);
    plan.chunks_exact(2)
        .map(|p| &text[p[0] as usize..p[1] as usize])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>().join(" ")
}

fn needs(names: &str, labels: &str, layout: &[i64], plan: &[i64]) -> String {
    let mut offsets = Vec::new();
    let (mut name, mut label) = (0, 0);
    for item in layout.chunks_exact(2) {
        let name_end = name + item[0] as usize;
        offsets.push((name, name_end, label, item[1]));
        name = name_end;
        label += item[1].max(0) as usize;
    }
    assert_eq!(plan.len() % 4, 0);
    let mut fields = Vec::new();
    let mut previous = None;
    for item in plan.chunks_exact(4) {
        let i = item[0] as usize;
        assert!(previous.is_none_or(|prev| prev < i));
        previous = Some(i);
        let (start, end, label, size) = offsets[i];
        assert_eq!((item[1], item[2]), (start as i64, end as i64));
        let name = &names[start..end];
        let shown = if size < 0 {
            assert_eq!(item[3], -1);
            name
        } else {
            assert!((0..=size).contains(&item[3]));
            &labels[label..label + item[3] as usize]
        };
        fields.push(i.to_string());
        fields.push(encode(name));
        fields.push(encode(shown));
    }
    if fields.is_empty() { "-".to_owned() } else { fields.join(",") }
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["S", text] => {
                    let text = decode(text);
                    encode(&reason(&text, $module::stderr_reason(&text).as_slice()))
                }
                ["T", kind, units, cap] => i64::from($module::text_ok(
                    kind.parse().unwrap(), units.parse().unwrap(), cap.parse().unwrap(),
                )).to_string(),
                ["W", kind, value, cap] => $module::whole_kind(
                    kind.parse().unwrap(), value.parse().unwrap(), cap.parse().unwrap(),
                ).to_string(),
                ["N", names, labels, layout, count, name_max, label_max] => {
                    let names = decode(names);
                    let labels = decode(labels);
                    let layout: Vec<i64> = if *layout == "-" { Vec::new() } else {
                        layout.split(',').map(|n| n.parse().unwrap()).collect()
                    };
                    let result = $module::needs_plan(&names, &labels, &layout,
                        count.parse().unwrap(), name_max.parse().unwrap(), label_max.parse().unwrap());
                    needs(&names, &labels, &layout, result.as_slice())
                }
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
    let mut trace = String::new();
    for i in 0..3000 {
        trace.push_str(&format!("  at frame{i} (/srv/app/file{i}.js:{i}:7)\n"));
    }
    trace.push_str("Error: boom\n");
    let mut names = String::new();
    let mut labels = String::new();
    let mut layout: Vec<i64> = Vec::new();
    for i in 0..20 {
        let name = format!("need{i}");
        let label = format!("label for need {i}");
        layout.push(name.len() as i64);
        layout.push(label.len() as i64);
        names.push_str(&name);
        labels.push_str(&label);
    }
    smoke_cell("stderr_reason L", rounds, 200,
        || { black_box(hand::stderr_reason(black_box(trace.as_str()))); },
        || { black_box(sol::stderr_reason(black_box(trace.as_str()))); });
    smoke_cell("needs_plan M", rounds, 100_000,
        || { black_box(hand::needs_plan(black_box(&names), black_box(&labels), black_box(&layout), 20, 64, 200)); },
        || { black_box(sol::needs_plan(black_box(&names), black_box(&labels), black_box(&layout), 20, 64, 200)); });
    smoke_cell("text_ok tiny", rounds, 2_000_000,
        || { black_box(hand::text_ok(black_box(1), black_box(10), black_box(200))); },
        || { black_box(sol::text_ok(black_box(1), black_box(10), black_box(200))); });
    smoke_cell("whole_kind tiny", rounds, 2_000_000,
        || { black_box(hand::whole_kind(black_box(1), black_box(10), black_box(200))); },
        || { black_box(sol::whole_kind(black_box(1), black_box(10), black_box(200))); });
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
