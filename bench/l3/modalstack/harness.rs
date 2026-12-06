#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

#[derive(Clone, Copy)]
enum Lane {
    Hand,
    #[cfg(pruv)]
    Pruv,
}

macro_rules! call {
    (@consume $value:expr, $consume:ident) => { $consume($value.as_slice()) };
    (@consume $value:expr) => { $value };
    ($lane:expr, $entry:ident($($arg:expr),*) $(, $consume:ident)?) => {
        match $lane {
            Lane::Hand => call!(@consume hand::$entry($($arg),*) $(, $consume)?),
            #[cfg(pruv)]
            Lane::Pruv => call!(@consume sol::$entry($($arg),*) $(, $consume)?),
        }
    };
}

fn show(values: &[i64]) -> String {
    let words: Vec<_> = values.iter().map(i64::to_string).collect();
    format!("[{}]", words.join(","))
}

fn case(line: &str, lane: Lane) -> String {
    let (op, words) = line.split_once(' ').unwrap_or((line, ""));
    let values: Vec<i64> = words.split_whitespace().map(|s| s.parse().unwrap()).collect();
    let n = |i: usize| values[i];
    let b = |i| n(i) != 0;
    match op {
        "radio_keep" | "want_children" | "block_unmark" | "block_mark" => {
            let end = 1 + n(0) as usize;
            let first = &values[1..end];
            let second = &values[end..];
            let flags: Vec<_> = second.iter().take(first.len()).map(|&x| x != 0).collect();
            match op {
                "radio_keep" => call!(lane, radio_keep(first, &flags), show),
                "want_children" => call!(lane, want_children(first, &flags, n(end + first.len())), show),
                "block_unmark" => call!(lane, block_unmark(first, second), show),
                _ => call!(lane, block_mark(first, second), show),
            }
        }
        "top_in" => {
            let in_doc: Vec<_> = values.iter().map(|&x| x != 0).collect();
            call!(lane, top_in(&in_doc)).to_string()
        }
        "is_top_modal" => u8::from(call!(lane, is_top_modal(b(0), b(1), b(2), b(3)))).to_string(),
        "tab_wrap" => call!(lane, tab_wrap(b(0), n(1), n(2))).to_string(),
        "release_focus" => call!(lane, release_focus(b(0), b(1), b(2), b(3), b(4), n(5))).to_string(),
        "focus_tries" => call!(lane, focus_tries()).to_string(),
        "focus_wait" => u8::from(call!(lane, focus_wait(b(0), n(1)))).to_string(),
        "frame_retry" => call!(lane, frame_retry(b(0), b(1), n(2))).to_string(),
        _ => panic!("Unknown case: {line}"),
    }
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};
    let radio = |len| {
        let groups: Vec<i64> = (0..len).map(|i| i % 7 - 1).collect();
        let checked: Vec<bool> = (0..len).map(|i| i % 13 == 0).collect();
        (groups, checked)
    };
    let (groups_m, checked_m) = radio(30);
    let (groups_l, checked_l) = radio(1000);
    let want: Vec<i64> = (0..40).collect();
    let marked: Vec<i64> = (20..60).rev().collect();
    let docs = [false, true, false, true, false];
    let sum = |values: &[i64]| values.iter().sum::<i64>();
    for (cell, calls) in [("radio_keep M", 10_000), ("radio_keep L", 1000),
                         ("block M", 10_000), ("top_in", 100_000),
                         ("tab_wrap", 100_000), ("release_focus", 100_000)] {
        let sample = |lane| {
            let start = Instant::now();
            let mut checksum = 0;
            for i in 0..calls {
                let i = black_box(i);
                let value = match cell {
                    "radio_keep M" => call!(lane, radio_keep(black_box(groups_m.as_slice()),
                        black_box(checked_m.as_slice())), sum),
                    "radio_keep L" => call!(lane, radio_keep(black_box(groups_l.as_slice()),
                        black_box(checked_l.as_slice())), sum),
                    "block M" => {
                        let w = black_box(want.as_slice());
                        let m = black_box(marked.as_slice());
                        call!(lane, block_unmark(w, m), sum) +
                            call!(lane, block_mark(w, m), sum)
                    }
                    "top_in" => call!(lane, top_in(black_box(docs.as_slice()))),
                    "tab_wrap" => call!(lane, tab_wrap(i % 2 == 0, i % 6 - 1, 5)),
                    _ => call!(lane, release_focus(i % 7 == 0, i % 3 != 0, i % 2 == 0,
                        i % 5 != 0, i % 4 == 0, i % 3)),
                };
                checksum += black_box(value);
            }
            (start.elapsed().as_nanos() as f64 / calls as f64, checksum)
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
        hand.sort_by(f64::total_cmp);
        pruv.sort_by(f64::total_cmp);
        let (h, p) = (hand[rounds / 2], pruv[rounds / 2]);
        println!("{cell}: hand {h:.2} ns, Pruv {p:.2} ns, Pruv/hand {:.3}", p / h);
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
