#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

#[cfg(pruv)]
use std::{hint::black_box, time::Instant};

#[derive(Clone, Copy)]
enum Lane {
    Hand,
    #[cfg(pruv)]
    Pruv,
}

// Serialize structs inside each lane so both nominal types stay local to their modules.
macro_rules! dispatch {
    ($lane:expr, $module:ident => $body:expr) => {{
        match $lane {
            Lane::Hand => { use hand as $module; $body }
            #[cfg(pruv)]
            Lane::Pruv => { use sol as $module; $body }
        }
    }};
}

fn decode(word: &str) -> String {
    let hex = &word[1..];
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn list<T>(word: &str, parse: impl Fn(&str) -> T) -> Vec<T> {
    if word == "-" { Vec::new() } else { word.split(',').map(parse).collect() }
}

fn show(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn card_words(line: i64, flags: &[bool]) -> String {
    let mut words = vec![line];
    words.extend(flags.iter().map(|&flag| flag as i64));
    show(&words)
}

fn case(input: &str, lane: Lane) -> String {
    let w: Vec<_> = input.split_whitespace().collect();
    let n = |i: usize| w[i].parse::<i64>().unwrap();
    let b = |i: usize| n(i) != 0;
    let ints = |i: usize| list(w[i], |word| word.parse::<i64>().unwrap());
    let bools = |i: usize| list(w[i], |word| word == "1");
    let ids = |i: usize| list(w[i], decode);
    dispatch!(lane, m => match w[0] {
        "state" => m::state_code(b(1), b(2), n(3)).to_string(),
        "unusable" => (m::unusable(b(1), n(2)) as i64).to_string(),
        "metered" => (m::default_is_metered(n(1)) as i64).to_string(),
        "accounts" => show(m::other_accounts(&ids(1), n(2), &decode(w[3])).as_slice()),
        "verdict" => m::account_verdict(&ints(1), &bools(2), &ints(3), &bools(4)).to_string(),
        "keys" => show(m::key_codes(&ints(1), &bools(2), &bools(3), &bools(4)).as_slice()),
        "max" => m::times_max().to_string(),
        "repaint" => show(m::repaint_update(&ints(1), n(2), &bools(3), &ints(4)).as_slice()),
        "timer" => m::timer_delay(&ints(1), n(2), b(3), n(4)).to_string(),
        "reset" => m::turn_reset_source(b(1), &ids(2), &decode(w[3])).to_string(),
        "recovery" => m::recovery_key(b(1), b(2), b(3)).to_string(),
        "running" => (m::any_running(&ints(1)) as i64).to_string(),
        "card" => {
            let p = m::card_plan(b(1), b(2), n(3), b(4), n(5), b(6), b(7), b(8),
                b(9), b(10), b(11), n(12), b(13), b(14), b(15), b(16));
            card_words(p.line, &[p.pending_buttons, p.now_disabled, p.cancel_disabled,
                p.no_account, p.other_button, p.other_disabled, p.repaint])
        }
        "bubble" => m::bubble_kind(b(1), b(2), n(3)).to_string(),
        _ => panic!("Unknown case {input}"),
    })
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    let ids: Vec<_> = (0..256).map(|i| format!("account-{i}")).collect();
    for (cell, size, iterations) in [
        ("other_accounts M", 256, 2_000),
        ("repaint_update M", 256, 1_000),
        ("repaint_update L", 4096, 100),
        ("card_plan tiny", 0, 100_000),
    ] {
        let times: Vec<i64> = (1..=size).rev().collect();
        let blocks = vec![true; size as usize];
        let sample = |lane| {
            let start = Instant::now();
            let mut sum = 0;
            for i in 0..iterations {
                let i = black_box(i);
                sum += dispatch!(lane, m => match cell {
                    "other_accounts M" => black_box(m::other_accounts(
                        black_box(&ids), 2, black_box("account-0"))).len() as i64,
                    "card_plan tiny" => {
                        let plan = black_box(m::card_plan(true, i % 2 == 0, i % 5, true,
                            4, false, false, false, false, false, true, i % 3,
                            false, false, false, false));
                        plan.line + plan.other_button as i64
                    }
                    _ => black_box(m::repaint_update(black_box(&times), i % 5,
                        black_box(&blocks), black_box(&times))).len() as i64,
                });
            }
            (start.elapsed().as_nanos(), sum)
        };
        let (mut hand, mut pruv) = (Vec::new(), Vec::new());
        for round in 0..rounds {
            let (h, p) = if round % 2 == 0 {
                (sample(Lane::Hand), sample(Lane::Pruv))
            } else {
                let p = sample(Lane::Pruv);
                (sample(Lane::Hand), p)
            };
            assert_eq!(h.1, p.1);
            hand.push(h.0);
            pruv.push(p.0);
        }
        let h = *hand.select_nth_unstable(rounds / 2).1;
        let p = *pruv.select_nth_unstable(rounds / 2).1;
        println!("{cell}: hand {h} ns, Pruv {p} ns / {iterations} calls, {:.3}x", p as f64 / h as f64);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(pruv)]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    assert_eq!(args[1], "cases");
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let hand = case(line, Lane::Hand);
        #[cfg(pruv)]
        println!("{hand}|{}", case(line, Lane::Pruv));
        #[cfg(not(pruv))]
        println!("{hand}");
    }
}
