use std::{env, fs, hint::black_box, time::Instant};

#[path = "hand/msgtagsin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

fn number(words: &mut std::str::SplitWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

fn string(words: &mut std::str::SplitWhitespace<'_>) -> String {
    let field = words.next().unwrap();
    if field == "-" { return String::new(); }
    let bytes = (0..field.len()).step_by(2)
        .map(|i| u8::from_str_radix(&field[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! cases {
    ($module:ident, $input:expr) => {{
        for line in $input.lines() {
            let mut words = line.split_whitespace();
            let kind = number(&mut words);
            let object = number(&mut words) == 1;
            let [a, b, c, d, e, f]: [String; 6] = std::array::from_fn(|_| string(&mut words));
            let facts: [i64; 6] = std::array::from_fn(|_| number(&mut words));
            let detail = match kind {
                1 => {
                    let array = number(&mut words) == 1;
                    let n = number(&mut words);
                    let (paths, flags): (Vec<String>, Vec<i64>) = (0..n).map(|_| (string(&mut words), number(&mut words))).unzip();
                    $module::paths_verdict(array, &paths, &flags)
                }
                4 => {
                    let array = number(&mut words) == 1;
                    let n = number(&mut words);
                    let (mut sessions, mut requests, mut budgets) = (Vec::new(), Vec::new(), Vec::new());
                    let (mut objects, mut budget_facts, mut budget_values, mut terminals) =
                        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                    for _ in 0..n {
                        sessions.push(string(&mut words));
                        requests.push(string(&mut words));
                        budgets.push(string(&mut words));
                        objects.push(number(&mut words));
                        budget_facts.push(number(&mut words));
                        budget_values.push(number(&mut words));
                        terminals.push(number(&mut words));
                    }
                    $module::targets_verdict(array, &sessions, &requests, &budgets, &objects, &budget_facts, &budget_values, &terminals)
                }
                14 => {
                    let plain = number(&mut words) == 1;
                    let n = number(&mut words);
                    let (engines, models): (Vec<String>, Vec<String>) = (0..n).map(|_| (string(&mut words), string(&mut words))).unzip();
                    $module::models_verdict(plain, &engines, &models)
                }
                _ => 0,
            };
            assert!(words.next().is_none());
            let code = $module::verdict(kind, object, &a, &b, &c, &d, &e, &f, &facts, detail);
            print!("{code} ");
            if code == 0 && (kind == 5 || (kind == 6 && facts[1] == 1)) {
                let source = if kind == 5 { &a } else { &b };
                let tag = $module::tag_name_clean(source);
                assert_eq!(tag.code, 0);
                for byte in source[tag.start as usize..tag.end as usize].bytes() { print!("{byte:02x}"); }
                println!();
            } else {
                println!("-");
            }
        }
    }};
}

fn time<T>(iterations: usize, mut call: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    for _ in 0..iterations { black_box(call()); }
    start.elapsed().as_secs_f64() * 1e9 / iterations as f64
}

macro_rules! smoke_cell {
    ($rounds:expr, $name:expr, $iterations:expr, $hand:expr, $pruv:expr) => {{
        let mut max_ratio: f64 = 0.0;
        for round in 0..$rounds {
            let (hand_ns, pruv_ns) = if round % 2 == 0 {
                (time($iterations, $hand), time($iterations, $pruv))
            } else {
                let pruv_ns = time($iterations, $pruv);
                (time($iterations, $hand), pruv_ns)
            };
            let ratio = pruv_ns / hand_ns;
            max_ratio = max_ratio.max(ratio);
            println!("{} round {}: {:.2} ns hand, {:.2} ns Pruv, {:.3}x", $name, round + 1, hand_ns, pruv_ns, ratio);
        }
        println!("{} max {:.3}x", $name, max_ratio);
    }};
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let origin = format!("HtTpS://{}", "😀".repeat(146));
    let name = format!("　{}  ", "한a".repeat(12));
    let sessions = (0..8).map(|i| format!("abcdef00-1234-abcd-5678-{i:012x}")).collect();
    let requests = (8..16).map(|i| format!("abcdef00-1234-abcd-5678-{i:012x}")).collect();
    let budgets = vec!["unlimited".to_owned(); 8];
    let objects = [1; 8];
    let terminals = [0; 8];
    let tiny = "abcdef00-1234-abcd-5678-0123456789ab";
    let facts = [1, 0, 0, 0, 0, 0];
    smoke_cell!(rounds, "origin_ok L", 50_000,
        || hand::origin_ok(black_box(&origin)), || pruv::origin_ok(black_box(&origin)));
    smoke_cell!(rounds, "targets M", 50_000,
        || hand::targets_verdict(black_box(true), black_box(&sessions), &requests, &budgets, &objects, &objects, &terminals, &terminals),
        || pruv::targets_verdict(black_box(true), black_box(&sessions), &requests, &budgets, &objects, &objects, &terminals, &terminals));
    smoke_cell!(rounds, "tag_name_clean M", 100_000,
        || hand::tag_name_clean(black_box(&name)), || pruv::tag_name_clean(black_box(&name)));
    smoke_cell!(rounds, "tiny verdict", 300_000,
        || hand::verdict(black_box(3), true, black_box(tiny), "", "", "", "", "", &facts, 0),
        || pruv::verdict(black_box(3), true, black_box(tiny), "", "", "", "", "", &facts, 0));
}

fn main() {
    let args: Vec<_> = env::args().collect();
    match args[1].as_str() {
        "hand" => cases!(hand, fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "pruv" => cases!(pruv, fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("unknown lane"),
    }
}
