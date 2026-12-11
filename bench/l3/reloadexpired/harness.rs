#[path = "@MODULE@"]
mod kernel;

use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_ascii_whitespace().map(|s| s.parse::<i64>().unwrap());
        let now = fields.next().unwrap();
        let history: Vec<_> = fields.collect();
        let count = kernel::expired_prefix(&history, now);
        print!("{count}");
        for timestamp in &history[count..] {
            print!(" {timestamp}");
        }
        println!();
    }
}
