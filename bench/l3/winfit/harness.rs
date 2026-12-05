#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod solution;

use std::io::{self, BufRead};
use std::hint::black_box;
use std::time::Instant;

fn columns<const N: usize>(rows: &[i64]) -> [Vec<i64>; N] {
    assert_eq!(rows.len() % N, 0);
    std::array::from_fn(|i| rows.iter().skip(i).step_by(N).copied().collect())
}

// Choose the lane once per case. Parse and transpose the input before timing.
macro_rules! execute {
    ($module:ident, $op:expr, $v:expr, $run:ident) => {
        match $op {
            "parse" => $run!(|| vec![$module::parse_window($v[0], $v[1], $v[2], $v[3], $v[4], $v[5])]),
            "plan" => {
                let [flags, x, y, w, h, slot] = columns($v);
                $run!(|| $module::parse_window_plan(&flags, &x, &y, &w, &h, &slot))
            }
            "overlap" => $run!(|| vec![$module::overlap_area(
                $v[0], $v[1], $v[2], $v[3], $v[4], $v[5], $v[6], $v[7])]),
            "fit" => {
                let [x, y, w, h] = columns(&$v[4..]);
                $run!(|| $module::fit_bounds($v[0], $v[1], $v[2], $v[3], &x, &y, &w, &h))
            }
            _ => panic!("bad operation"),
        }
    };
}

fn evaluate(op: &str, values: &[i64], pruv: bool, repeats: usize) -> String {
    if pruv && ((op == "plan" && cfg!(off_plan)) || (op == "fit" && cfg!(off_fit))
        || (op == "parse" && cfg!(off_parse)) || (op == "overlap" && cfg!(off_overlap))) {
        return "off".into();
    }
    // A local macro keeps the timing loop monomorphized for each lane.
    macro_rules! run {
        ($call:expr) => {{
            let call = $call;
            if repeats == 0 {
                call().as_slice().iter().map(i64::to_string).collect::<Vec<_>>().join(" ")
            } else {
                let start = Instant::now();
                for _ in 0..repeats {
                    black_box(black_box(&call)());
                }
                eprintln!("{}", start.elapsed().as_secs_f64() * 1e9 / repeats as f64);
                String::new()
            }
        }};
    }
    let values = black_box(values);
    if pruv { execute!(solution, op, values, run) } else { execute!(hand, op, values, run) }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let op = words.next().unwrap();
        let values: Vec<i64> = words.map(|word| word.parse().unwrap()).collect();
        if args.is_empty() {
            println!("{}|{}", evaluate(op, &values, false, 0), evaluate(op, &values, true, 0));
        } else {
            evaluate(op, &values, args[0] == "pruv", args[1].parse().unwrap());
        }
    }
}
