#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod compiled;
#[cfg(pruv)]
use compiled as selected;
#[cfg(not(pruv))]
use hand as selected;

use std::io::{self, BufRead, BufWriter, Write};
#[cfg(pruv)]
use std::{hint::black_box, time::Instant};

fn text(words: &mut std::str::SplitWhitespace<'_>) -> String {
    let hex = words.next().unwrap().strip_prefix('@').unwrap();
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn vector(words: &mut std::str::SplitWhitespace<'_>) -> Vec<String> {
    let n: usize = words.next().unwrap().parse().unwrap();
    (0..n).map(|_| text(words)).collect()
}

fn number(words: &mut std::str::SplitWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

fn cases() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = line.split_whitespace();
        let command = words.next().unwrap();
        let answer: Vec<i64> = match command {
            "header_key" => vec![i64::from(selected::header_key(&text(&mut words)))],
            "window_start" => vec![selected::window_start(&vector(&mut words),
                &text(&mut words), number(&mut words))],
            "header_changes" => selected::header_changes(&vector(&mut words), &vector(&mut words),
                &vector(&mut words), &vector(&mut words)).as_slice().to_vec(),
            "turns_plan" => {
                let plan = selected::turns_plan(&vector(&mut words), &vector(&mut words),
                    &vector(&mut words), &vector(&mut words));
                assert_eq!(plan.new_at.len(), plan.base_at.len());
                let mut answer = vec![i64::from(plan.removed), plan.new_at.len() as i64];
                answer.extend(plan.new_at);
                answer.extend(plan.base_at);
                answer
            }
            "turn_patch_plan" => {
                let plan = selected::turn_patch_plan(&vector(&mut words), &vector(&mut words),
                    &vector(&mut words), &vector(&mut words), &vector(&mut words), &vector(&mut words),
                    &vector(&mut words), &vector(&mut words));
                let mut answer = vec![i64::from(plan.whole), plan.fields.len() as i64];
                answer.extend(plan.fields);
                answer.extend(plan.activity);
                answer
            }
            "reply_delta" => vec![selected::reply_delta(&text(&mut words), &text(&mut words))],
            "changed_parts" => vec![selected::changed_parts(&text(&mut words), &text(&mut words),
                &text(&mut words), &text(&mut words), &text(&mut words), &text(&mut words),
                &text(&mut words), &text(&mut words), number(&mut words), number(&mut words),
                number(&mut words) != 0)],
            _ => panic!("unknown request {command}"),
        };
        assert!(words.next().is_none());
        writeln!(out, "{}", answer.iter().map(i64::to_string).collect::<Vec<_>>().join(" "))?;
    }
    out.flush()
}

#[cfg(pruv)]
fn measure<H, P>(label: &str, rounds: usize, repeats: usize, hand: impl Fn() -> H, pruv: impl Fn() -> P) {
    fn batch<T>(repeats: usize, f: &impl Fn() -> T) -> f64 {
        let start = Instant::now();
        for _ in 0..repeats { black_box(f()); }
        start.elapsed().as_secs_f64() * 1e6 / repeats as f64
    }
    black_box(hand());
    black_box(pruv());
    let mut hand_us = Vec::new();
    let mut pruv_us = Vec::new();
    for round in 0..rounds {
        if round % 2 == 0 {
            hand_us.push(batch(repeats, &hand));
            pruv_us.push(batch(repeats, &pruv));
        } else {
            pruv_us.push(batch(repeats, &pruv));
            hand_us.push(batch(repeats, &hand));
        }
    }
    hand_us.sort_by(f64::total_cmp);
    pruv_us.sort_by(f64::total_cmp);
    let hand = hand_us[rounds / 2];
    let pruv = pruv_us[rounds / 2];
    println!("{label}: hand={hand:.3} us Pruv={pruv:.3} us ratio={:.2}x", pruv / hand);
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    for (label, n, repeats) in [("turns_plan M", 512, 256), ("turns_plan L", 16384, 12)] {
        let ids: Vec<_> = (0..n).map(|i| format!("turn-{i}")).collect();
        let before: Vec<_> = (0..n).map(|i| format!(r#"{{"id":"turn-{i}","value":0}}"#)).collect();
        let mut after = before.clone();
        for i in (0..n).step_by(7) {
            after[i] = format!(r#"{{"id":"turn-{i}","value":1}}"#);
        }
        measure(label, rounds, repeats,
            || hand::turns_plan(black_box(&ids), &before, &ids, &after),
            || selected::turns_plan(black_box(&ids), &before, &ids, &after));
    }
    let fields = vec!["reply".into(), "activity".into(), "state".into()];
    let before = vec![r#""""#.into(), "[]".into(), r#""open""#.into()];
    let after = vec![r#""안녕""#.into(), "[]".into(), r#""closed""#.into()];
    let ids: Vec<_> = (0..512).map(|i| format!("activity-{i}")).collect();
    let mut next_ids = ids.clone();
    next_ids.rotate_left(1);
    let old_texts: Vec<_> = ids.iter().map(|id| format!(r#"{{"id":"{id}","value":0}}"#)).collect();
    let mut new_texts = old_texts.clone();
    new_texts.rotate_left(1);
    new_texts[0] = r#"{"id":"activity-1","value":1}"#.into();
    measure("turn_patch_plan M", rounds, 256,
        || hand::turn_patch_plan(black_box(&fields), &fields, &before, &after, &ids, &old_texts, &next_ids, &new_texts),
        || selected::turn_patch_plan(black_box(&fields), &fields, &before, &after, &ids, &old_texts, &next_ids, &new_texts));
    let old = "안😀".repeat(16384);
    let new = format!("{old}!");
    measure("reply_delta L", rounds, 128,
        || hand::reply_delta(black_box(&old), black_box(&new)),
        || selected::reply_delta(black_box(&old), black_box(&new)));
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("cases") => cases(),
        #[cfg(pruv)]
        Some("perf") => { perf(args.next().unwrap().parse().unwrap()); Ok(()) }
        _ => panic!("expected cases or perf"),
    }
}
