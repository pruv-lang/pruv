#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::time::{Duration, Instant};

fn flag(word: &str) -> bool {
    assert!(word == "0" || word == "1");
    word == "1"
}

fn integer(word: &str) -> i64 {
    word.parse().unwrap()
}

fn string(word: &str) -> String {
    let hex = word.strip_prefix('x').unwrap();
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn roles(word: &str) -> Vec<i64> {
    let list = word.strip_prefix('a').unwrap();
    if list.is_empty() {
        return Vec::new();
    }
    list.split(',').map(integer).collect()
}

macro_rules! evaluate {
    ($module:ident, $entry:expr, $args:expr) => {{
        let a = $args;
        match $entry {
            "boundary_code" => $module::boundary_code(flag(a[0]), flag(a[1])),
            "keys_line_mask" => $module::keys_line_mask(flag(a[0]), flag(a[1])),
            "run_allow_state" => $module::run_allow_state(flag(a[0]), flag(a[1]), integer(a[2]), flag(a[3]), flag(a[4])),
            "toggle_needs_confirm" => i64::from($module::toggle_needs_confirm(flag(a[0]))),
            "owner_sees" => i64::from($module::owner_sees(flag(a[0]), flag(a[1]))),
            "run_view_present" => i64::from($module::run_view_present(&string(a[0]), flag(a[1]))),
            "project_id_source" => $module::project_id_source(flag(a[0]), flag(a[1])),
            "is_editor" => i64::from($module::is_editor(&roles(a[0]))),
            "may_run" => i64::from($module::may_run(flag(a[0]), &string(a[1]), flag(a[2]))),
            "participant_run_provider" => $module::participant_run_provider(integer(a[0])),
            "run_session_provider" => $module::run_session_provider(flag(a[0]), flag(a[1]), &string(a[2]), &string(a[3]), flag(a[4]), integer(a[5])),
            "key_tail_start" => $module::key_tail_start(&string(a[0])),
            "run_open" => i64::from($module::run_open(flag(a[0]), flag(a[1]))),
            "has_key_tail" => i64::from($module::has_key_tail(&string(a[0]))),
            "default_model_swap" => i64::from($module::default_model_swap(&string(a[0]), integer(a[1]))),
            "input_blocked" => i64::from($module::input_blocked(&string(a[0]), flag(a[1]))),
            "remove_disabled" => i64::from($module::remove_disabled(&string(a[0]), flag(a[1]))),
            entry => panic!("Unknown entry: {entry}"),
        }
    }};
}

fn cases(path: &str) {
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let (entry, args) = line.split_once(' ').unwrap();
        let args: Vec<_> = args.split_ascii_whitespace().collect();
        let expected_to_match = evaluate!(hand, entry, &args);
        #[cfg(pruv)]
        println!("{expected_to_match}|{}", evaluate!(sol, entry, &args));
        #[cfg(not(pruv))]
        println!("{expected_to_match}");
    }
}

fn time(loops: usize, mut call: impl FnMut(usize) -> i64) -> (Duration, i64) {
    let start = Instant::now();
    let mut sum = 0_i64;
    for i in 0..loops {
        sum = sum.wrapping_add(black_box(call(i)));
    }
    (start.elapsed(), black_box(sum))
}

macro_rules! cell {
    ($rounds:expr, $name:literal, $loops:expr, |$module:ident, $i:ident| $call:expr) => {{
        let run_hand = || time($loops, |$i| { use hand as $module; $call });
        #[cfg(pruv)]
        let run_pruv = || time($loops, |$i| { use sol as $module; $call });
        #[cfg(pruv)]
        let mut ratios = Vec::new();
        for round in 0..$rounds {
            #[cfg(pruv)]
            {
                let (hand, pruv) = if round % 2 == 0 {
                    let hand = run_hand();
                    (hand, run_pruv())
                } else {
                    let pruv = run_pruv();
                    (run_hand(), pruv)
                };
                assert_eq!(hand.1, pruv.1, "{}", $name);
                let ratio = pruv.0.as_secs_f64() / hand.0.as_secs_f64();
                ratios.push(ratio);
                println!("{} round {} hand {:.3} ms Pruv {:.3} ms Pruv/hand {:.3}",
                    $name, round + 1, hand.0.as_secs_f64() * 1000.0,
                    pruv.0.as_secs_f64() * 1000.0, ratio);
            }
            #[cfg(not(pruv))]
            println!("{} round {} hand {:.3} ms", $name, round + 1, run_hand().0.as_secs_f64() * 1000.0);
        }
        #[cfg(pruv)]
        {
            ratios.sort_by(|x, y| x.total_cmp(y));
            println!("{} median Pruv/hand {:.3}", $name, ratios[ratios.len() / 2]);
        }
    }};
}

fn perf(rounds: usize) {
    let medium = ["***-abc", "abc", "é…12", ".....", ""];
    let long = [".".repeat(16_384) + "A", "-".repeat(16_384)];
    cell!(rounds, "run_allow_state M", 300_000, |m, i| {
        let i = black_box(i);
        m::run_allow_state(i % 7 != 0, i % 2 == 0, (i % 3) as i64, i % 5 != 0, i % 11 == 0)
    });
    cell!(rounds, "key_tail M", 300_000, |m, i| m::key_tail_start(black_box(medium[i % medium.len()])));
    cell!(rounds, "key_tail L", 1_000, |m, i| m::key_tail_start(black_box(long[i % long.len()].as_str())));
    cell!(rounds, "may_run M", 300_000, |m, i| {
        i64::from(m::may_run(black_box(i % 3 != 0), black_box(medium[i % medium.len()]), black_box(i % 2 != 0)))
    });
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap();
    let arg = args.next().unwrap();
    match mode.as_str() {
        "cases" => cases(&arg),
        "perf" => perf(arg.parse().unwrap()),
        _ => panic!("Unknown mode: {mode}"),
    }
}
