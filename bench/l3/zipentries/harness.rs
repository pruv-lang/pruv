#![allow(dead_code, unused_mut, unused_variables, unused_parens, unused_imports)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

@ABI@

struct Case {
    op: u8,
    a: usize,
    b: usize,
    bytes: Vec<u8>,
}

impl Case {
    fn parse(line: &str) -> Self {
        let mut fields = line.split_whitespace();
        let op = fields.next().unwrap().as_bytes()[0];
        let a = fields.next().unwrap().parse().unwrap();
        let b = fields.next().unwrap().parse().unwrap();
        let hex = fields.next().unwrap_or("");
        let bytes = (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        Self { op, a, b, bytes }
    }

    fn run(&self, pruv: bool, print: bool) {
        let data = black_box(self.bytes.as_slice());
        let scalar = match (pruv, self.op) {
            (false, b'E') => {
                let out = black_box(hand::read_entries(data));
                if print { show(&out); }
                return;
            }
            (true, b'E') => {
                let out = black_box(sol::read_entries(data));
                if print { show(result_slice(&out)); }
                return;
            }
            (false, b'F') => hand::find_end_record(data),
            (true, b'F') => sol::find_end_record(data),
            (false, b'Q') => hand::check_extra(data, self.a, self.b),
            (true, b'Q') => sol::check_extra(data, self.a as i64, self.b as i64),
            (false, b'L') => hand::link_check(data, self.a as i64),
            (true, b'L') => sol::link_check(data, self.a as i64),
            _ => panic!("unknown operation"),
        };
        black_box(scalar);
        if print { println!("{scalar}"); }
    }
}

fn show(values: &[i64]) {
    println!("{}", values.iter().map(i64::to_string).collect::<Vec<_>>().join(" "));
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let stdin = io::stdin().lock();
    let cases = stdin.lines().map(|line| Case::parse(&line.unwrap()));
    if lane != "perf" {
        for case in cases {
            case.run(lane == "pruv", true);
        }
        return;
    }
    let rounds: usize = args.next().unwrap().parse().unwrap();
    let cells = ["read_entries L", "read_entries M", "find_end_record L", "check_extra M"];
    let repetitions = [6, 150, 150, 800];
    for ((name, repeats), case) in cells.into_iter().zip(repetitions).zip(cases) {
        case.run(false, false);
        case.run(true, false);
        let mut total = [0.0; 2];
        for round in 0..rounds {
            for offset in 0..2 {
                let side = (round + offset) % 2;
                let start = Instant::now();
                for _ in 0..repeats {
                    case.run(side == 1, false);
                }
                total[side] += start.elapsed().as_secs_f64();
            }
        }
        let scale = 1e6 / (rounds * repeats) as f64;
        println!("{name}: hand {:.2} us, Pruv {:.2} us, {:.2}x (smoke only)",
            total[0] * scale, total[1] * scale, total[1] / total[0]);
    }
}
