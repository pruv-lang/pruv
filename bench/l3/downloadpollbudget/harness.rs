#[path = "@MODULE@"]
mod kernel;

use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_ascii_whitespace();
        let entry = fields.next().unwrap();
        let args: [i64; 3] = std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
        assert!(fields.next().is_none());
        let [a, b, c] = args;
        let result = match entry {
            "deadline" => kernel::poll_deadline(a, b, c),
            "delay" => kernel::poll_delay(a, b, c),
            _ => panic!("unknown entry: {entry}"),
        };
        println!("{entry} {result}");
    }
}
