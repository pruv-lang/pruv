#[path = "@HAND@"]
mod hand;
@SOLUTION@

use std::hint::black_box;
use std::time::Instant;

fn ints(s: &str) -> Vec<i64> {
    s.split_whitespace().map(|w| w.parse().unwrap()).collect()
}

fn show(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(" ")
}

fn cases(path: &str) {
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let fields: Vec<_> = line.split('|').collect();
        let answer = match fields.as_slice() {
            ["P", context, hunks, rows] => {
                let result = sol::plan_pieces(&ints(hunks), &ints(rows), *context == "1");
                show(result.as_slice())
            }
            ["H", from, to, kinds] => {
                sol::hunk_kind(&ints(kinds), from.parse().unwrap(), to.parse().unwrap()).to_string()
            }
            ["C", from, to, ni, labels] => {
                sol::chip_label(&ints(ni), from.parse().unwrap(), to.parse().unwrap(), &ints(labels))
                    .to_string()
            }
            _ => panic!("Invalid case {line}"),
        };
        println!("{answer}");
    }
}

fn smoke(rounds: usize) {
    let hunks: Vec<_> = (0..100_000).map(|i| if i % 2 == 0 { i } else { -1 }).collect();
    let rows: Vec<_> = hunks.iter().map(|&h| if h >= 0 { 2 } else { 20 }).collect();
    let adds = vec![2; 40_000];
    let dels = vec![3; 40_000];
    let ni = [-1, 0, 1, 2, 3, 4, 2, 1];
    let labels = [4, -1, 8, 5];

    macro_rules! lane {
        ($implementation:ident) => {{
            let start = Instant::now();
            let pieces = black_box($implementation::plan_pieces(
                black_box(&hunks), black_box(&rows), black_box(true),
            ));
            let plan_ns = start.elapsed().as_nanos();
            let plan = pieces.as_slice().iter().fold(0_i64, |sum, &v| {
                sum.wrapping_mul(31).wrapping_add(v)
            });

            let start = Instant::now();
            let del = black_box($implementation::hunk_kind(
                black_box(&dels), black_box(0), black_box(40_000),
            ));
            let del_ns = start.elapsed().as_nanos();

            let start = Instant::now();
            let add = black_box($implementation::hunk_kind(
                black_box(&adds), black_box(0), black_box(40_000),
            ));
            let add_ns = start.elapsed().as_nanos();

            let start = Instant::now();
            let mut chip = 0;
            for call in 0..1_000_000 {
                let from = black_box(call % 6);
                chip += black_box($implementation::chip_label(
                    black_box(&ni), from, black_box(from + 3), black_box(&labels),
                ));
            }
            let chip_ns = start.elapsed().as_nanos();
            ([plan_ns, del_ns, add_ns, chip_ns], [plan, del, add, chip])
        }};
    }

    for round in 0..rounds {
        let ((hand_ns, hand_sum), (pruv_ns, pruv_sum)) = if round % 2 == 0 {
            (lane!(hand), lane!(sol))
        } else {
            let pruv = lane!(sol);
            (lane!(hand), pruv)
        };
        assert_eq!(hand_sum, pruv_sum);
        for (i, name) in ["plan L", "del L", "add L", "chip M"].iter().enumerate() {
            println!("round {} {name} hand={} ns Pruv={} ns checksum={}",
                round + 1, hand_ns[i], pruv_ns[i], hand_sum[i]);
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "smoke" => smoke(args[2].parse().unwrap()),
        mode => panic!("Unknown mode {mode}"),
    }
}
