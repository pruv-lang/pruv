#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, Read};
use std::time::Instant;

// The LLVM binding uses its ABI record for inout and its value record elsewhere.
#[cfg(pruv_llvm)]
mod llvm_lane {
    pub use super::sol::{around_range, count_lf, cut_after, cut_before, read_block,
        split_budget, whole_len, window_lines};
    use super::sol;

    macro_rules! scan_as {
        ($($type:ident)::+, $s:expr) => {
            $($type)::+ {
                from: $s.from, target: $s.target, to: $s.to, newlines: $s.newlines,
                start_offset: $s.start_offset, end_offset: $s.end_offset,
                target_start: $s.target_start, target_end: $s.target_end,
                last_start: $s.last_start, prev_start: $s.prev_start,
                offset: $s.offset, last: $s.last,
            }
        };
    }

    pub fn new_scan(from: i64, target: i64, to: i64) -> sol::pruv_elements::Scan {
        let scan = sol::new_scan(from, target, to);
        scan_as!(sol::pruv_elements::Scan, scan)
    }

    pub fn scan_block(scan: &mut sol::pruv_elements::Scan, bytes: &[u8]) {
        sol::scan_block(scan, bytes);
    }

    pub fn around_totals(scan: sol::pruv_elements::Scan, size: i64) -> sol::Totals {
        sol::around_totals(scan_as!(sol::Scan, scan), size)
    }
}

fn unhex(value: &str) -> Vec<u8> {
    if value == "-" { return Vec::new(); }
    (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}

fn option(word: &str) -> (bool, i64) {
    if word == "-" { return (false, 0); }
    (true, word.parse().unwrap())
}

fn slice(bytes: &[u8], offset: i64, length: i64) -> &[u8] {
    &bytes[offset as usize..(offset + length) as usize]
}

macro_rules! cases {
    ($lane:ident, $input:expr) => {
        for line in $input.lines() {
            let mut words = line.split_ascii_whitespace();
            let kind = words.next().unwrap();
            let bytes = unhex(words.next().unwrap());
            if kind == "cut" {
                let edge = words.next().unwrap().parse().unwrap();
                println!("[{},{},{}]", $lane::whole_len(&bytes),
                    $lane::cut_before(&bytes, edge), $lane::cut_after(&bytes));
                continue;
            }
            assert_eq!(kind, "around");
            let block_size: usize = words.next().unwrap().parse().unwrap();
            let target = words.next().unwrap().parse().unwrap();
            let (has_before, before) = option(words.next().unwrap());
            let (has_after, after) = option(words.next().unwrap());
            let (has_max, max) = option(words.next().unwrap());
            let range = $lane::around_range(target, has_before, before, has_after, after, has_max, max);
            let mut scan = $lane::new_scan(range.from, range.target, range.to);
            for block in bytes.chunks(block_size) {
                $lane::scan_block(&mut scan, block);
            }
            let totals = $lane::around_totals(scan, bytes.len() as i64);
            if !totals.ok {
                println!(r#"{{"ok":false,"totalLines":{},"from":0,"to":0,"target":0,"truncated":false,"bytes":0,"hex":"","targetTruncated":false}}"#,
                    totals.total_lines);
                continue;
            }
            let plan = $lane::split_budget(totals.start_offset, totals.target_start,
                totals.target_end, totals.end, range.max_bytes);
            let before_at = totals.target_start - plan.before_len;
            let mut before = slice(&bytes, before_at, plan.before_len);
            if plan.before_cut {
                before = &before[$lane::cut_before(before, bytes[before_at as usize - 1])..];
            }
            let mut target = slice(&bytes, totals.target_start, plan.target_len);
            if plan.target_cut { target = &target[..$lane::whole_len(target)]; }
            let mut after = slice(&bytes, totals.target_end, plan.after_len);
            if plan.after_cut { after = &after[..$lane::cut_after(after)]; }
            let mut used = Vec::with_capacity(before.len() + target.len() + after.len());
            for piece in [before, target, after] { used.extend_from_slice(piece); }
            let text = String::from_utf8_lossy(&used);
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
            let result = $lane::window_lines(text, used.len() as i64, totals.shown,
                $lane::count_lf(before), totals.total_lines);
            let mut hex = String::new();
            for byte in &used { write!(&mut hex, "{byte:02x}").unwrap(); }
            println!(r#"{{"ok":true,"totalLines":{},"from":{},"to":{},"target":{},"truncated":{},"bytes":{},"hex":"{}","targetTruncated":{}}}"#,
                totals.total_lines, result.from, result.to, totals.shown,
                plan.before_cut || plan.after_cut || plan.target_cut, used.len(), hex, plan.target_cut);
        }
    };
}

fn sample(calls: usize, mut call: impl FnMut()) -> f64 {
    let start = Instant::now();
    for _ in 0..calls { call(); }
    start.elapsed().as_nanos() as f64 / calls as f64
}

fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_unstable_by(|a, b| a.total_cmp(b));
    samples[samples.len() / 2]
}

// One round of the three smoke cells for one lane.
macro_rules! round {
    ($lane:ident, $block:expr) => {{
        let scan = sample(32, || {
            let mut scan = $lane::new_scan(1, 100, 200);
            $lane::scan_block(&mut scan, black_box(&$block));
            black_box(scan);
        });
        let split = sample(1_000_000, || {
            black_box($lane::split_budget(black_box(0), black_box(12), black_box(23),
                black_box(70), black_box(31)));
        });
        let whole = sample(1_000_000, || {
            black_box($lane::whole_len(black_box(b"short\xe2\x82")));
        });
        [scan, split, whole]
    }};
}

fn report(label: &str, rounds: &[[f64; 3]]) {
    let cell = |i: usize| median(rounds.iter().map(|r| r[i]).collect());
    println!("smoke {label} medians (ns/call) scan_block 1 MiB={:.1} split_budget={:.3} whole_len={:.3}",
        cell(0), cell(1), cell(2));
}

// Hand and Pruv alternate inside every round; the order flips each round.
fn perf(rounds: usize) {
    let mut block = vec![b'x'; hand::read_block()];
    for line in block.chunks_mut(16) { line[15] = b'\n'; }
    let mut hand_rounds = Vec::with_capacity(rounds);
    #[cfg(not(hand_only))]
    let mut pruv_rounds = Vec::with_capacity(rounds);
    for _round in 0..rounds {
        #[cfg(not(hand_only))]
        {
            #[cfg(pruv_llvm)]
            use llvm_lane as pruv;
            #[cfg(not(pruv_llvm))]
            use sol as pruv;
            if _round % 2 == 0 {
                hand_rounds.push(round!(hand, block));
                pruv_rounds.push(round!(pruv, block));
            } else {
                pruv_rounds.push(round!(pruv, block));
                hand_rounds.push(round!(hand, block));
            }
        }
        #[cfg(hand_only)]
        hand_rounds.push(round!(hand, block));
    }
    report("hand", &hand_rounds);
    #[cfg(not(hand_only))]
    report("pruv", &pruv_rounds);
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("perf") => {
            let rounds = args.next().unwrap().parse().unwrap();
            assert!(rounds > 0);
            perf(rounds);
        }
        Some("cases") => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).unwrap();
            match args.next().as_deref() {
                Some("hand") => cases!(hand, input),
                #[cfg(all(not(hand_only), not(pruv_llvm)))]
                Some("pruv") => cases!(sol, input),
                #[cfg(pruv_llvm)]
                Some("pruv") => cases!(llvm_lane, input),
                _ => panic!("expected lane"),
            }
        }
        _ => panic!("expected cases or perf"),
    }
}
