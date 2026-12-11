#[path = "@MODULE@"]
mod solution;

use std::io::{self, BufRead};

struct Clock {
    now: f64,
    reads: usize,
}

impl Clock {
    fn now(&mut self) -> f64 {
        self.reads += 1;
        self.now
    }
}

fn wait_with_clock(deadline: Option<f64>, clock: &mut Clock) -> f64 {
    let reading = deadline.map(|deadline| solution::Reading {
        deadline,
        now: clock.now(),
    });
    solution::wait_within(reading)
}

fn number(hex: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(hex, 16).unwrap())
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_ascii_whitespace();
        let name = fields.next().unwrap();
        let encoded_deadline = fields.next().unwrap();
        let deadline = (encoded_deadline != "-").then(|| number(encoded_deadline));
        let encoded_now = fields.next().unwrap();
        let mut clock = Clock {
            now: number(encoded_now),
            reads: 0,
        };
        let result = wait_with_clock(deadline, &mut clock);
        println!(
            "{name} {encoded_deadline} {encoded_now} {:016x} {}",
            result.to_bits(),
            clock.reads
        );
    }
}
