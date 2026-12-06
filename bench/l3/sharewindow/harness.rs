#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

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

fn vector(word: &str) -> Vec<i64> {
    if word == "-" { return Vec::new(); }
    word.split(',').map(number).collect()
}

fn tag_wire(header: &str, spans: &[i64]) -> String {
    if spans.is_empty() { return "-".into(); }
    if spans.len() % 2 != 0 { return "<odd number of span fields>".into(); }
    let mut tags = Vec::new();
    for pair in spans.chunks_exact(2) {
        let (Ok(offset), Ok(length)) = (usize::try_from(pair[0]), usize::try_from(pair[1])) else {
            return "<negative span>".into();
        };
        let tag = offset.checked_add(length).and_then(|end| header.get(offset..end));
        match tag {
            Some(tag) if !tag.is_empty() => {
                tags.push(tag.bytes().map(|b| format!("{b:02x}")).collect::<String>());
            }
            _ => return "<invalid tag span>".into(),
        }
    }
    tags.join(",")
}

macro_rules! lane {
    ($module:ident, $evaluate:ident) => {
        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["R", wire] => {
                    let header = decode(wire);
                    tag_wire(&header, $module::rank_tags(&header).as_slice())
                }
                ["P", stamps, head, now, ms] =>
                    $module::window_prune(&vector(stamps), number(head), number(now), number(ms)).to_string(),
                ["W", stamps, head, now, count, ms] =>
                    $module::window_retry(&vector(stamps), number(head), number(now), number(count), number(ms)).to_string(),
                ["I", stamps, head] =>
                    u8::from($module::window_idle(&vector(stamps), number(head))).to_string(),
                ["M"] => $module::map_max().to_string(),
                ["E", flags, max] => $module::evict_plan(&vector(flags), number(max)).to_string(),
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
        let fields: Vec<_> = line.split('|').collect();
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
    let header = (0..250).map(|i| format!("x{i};q=0.{}", i % 10))
        .collect::<Vec<_>>().join(",");
    smoke_cell("rank_tags M", rounds, 1000,
        || { black_box(hand::rank_tags(black_box(header.as_str()))); },
        || { black_box(sol::rank_tags(black_box(header.as_str()))); });

    let stamps: Vec<i64> = (0..10_000).collect();
    macro_rules! retry {
        ($module:ident) => {{
            let mut head = 0;
            for now in (1000..10_000).step_by(100) {
                let now = black_box(now);
                black_box($module::window_retry(black_box(&stamps), head, now, 3, 1000));
                // The synthetic series contains each millisecond once.
                head = (now - 999) as usize;
            }
        }};
    }
    smoke_cell("window_retry L", rounds, 250, || retry!(hand), || retry!(sol));

    let flags: Vec<i64> = (0..2048).map(|i| i64::from(i % 10 == 0)).collect();
    smoke_cell("evict_plan M", rounds, 4096,
        || { black_box(hand::evict_plan(black_box(&flags), 2048)); },
        || { black_box(sol::evict_plan(black_box(&flags), 2048)); });
    smoke_cell("window_idle tiny", rounds, 1_000_000,
        || { black_box(hand::window_idle(black_box(&stamps), black_box(10_000))); },
        || { black_box(sol::window_idle(black_box(&stamps), black_box(10_000))); });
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
