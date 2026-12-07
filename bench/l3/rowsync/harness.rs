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

fn cases() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = line.split_whitespace();
        let command = words.next().unwrap();
        let nums: Vec<i64> = words.map(|word| word.parse().unwrap()).collect();
        match command {
            "plan" => {
                let n = nums[0] as usize;
                let m = nums[1] as usize;
                let old_keys = &nums[4..4 + n];
                let old_sigs = &nums[4 + n..4 + 2 * n];
                let keys = &nums[4 + 2 * n..4 + 2 * n + m];
                let sigs = &nums[4 + 2 * n + m..];
                write!(out, "{}", i64::from(selected::menu_should_close(nums[2], nums[3], keys, sigs)))?;
                let plan = selected::sync_plan(old_keys, old_sigs, keys, sigs);
                // as_slice: the rs/llvm plan holds PruvOwned columns (no Index), the Vec columns have it too.
                let (op, a, b) = (plan.op.as_slice(), plan.a.as_slice(), plan.b.as_slice());
                assert_eq!(op.len(), a.len());
                assert_eq!(a.len(), b.len());
                for i in 0..op.len() {
                    write!(out, " {} {} {}", op[i], a[i], b[i])?;
                }
                writeln!(out)?;
            }
            "restore" => {
                let n = nums[4] as usize;
                let m = nums[5] as usize;
                let keys = &nums[6..6 + n];
                let ends = &nums[6 + n..6 + 2 * n];
                let acts = &nums[6 + 2 * n..6 + 2 * n + m];
                let disabled: Vec<bool> = nums[6 + 2 * n + m..].iter().map(|&v| v != 0).collect();
                let result = selected::restore_target(nums[0], nums[1] != 0, nums[2], nums[3],
                    keys, ends, acts, &disabled);
                writeln!(out, "{} {}", result.code, result.row)?;
            }
            _ => panic!("unknown request {command}"),
        }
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
    for (label, n, repeats) in [("sync_plan M", 512, 256), ("sync_plan L", 16384, 12)] {
        let old: Vec<i64> = (0..n).collect();
        let mut keys = old.clone();
        if n == 512 { keys[480..].rotate_left(1); } else { keys.reverse(); }
        let sigs = vec![0; n as usize];
        measure(label, rounds, repeats,
            || hand::sync_plan(black_box(&old), black_box(&sigs), black_box(&keys), black_box(&sigs)),
            || selected::sync_plan(black_box(&old), black_box(&sigs), black_box(&keys), black_box(&sigs)));
    }
    let keys: Vec<i64> = (0..512).collect();
    let ends: Vec<i64> = (1..=512).collect();
    let acts = vec![0; 512];
    let disabled = vec![false; 512];
    measure("restore_target M", rounds, 8192,
        || hand::restore_target(black_box(510), false, 510, 0, black_box(&keys), &ends, &acts, &disabled),
        || selected::restore_target(black_box(510), false, 510, 0, black_box(&keys), &ends, &acts, &disabled));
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
