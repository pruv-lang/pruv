use std::io::{self, BufRead};

mod solution;

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let bytes: Vec<_> = (0..line.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&line[at..at + 2], 16).unwrap())
            .collect();
        let input = std::str::from_utf8(&bytes).unwrap();
        println!("{}", solution::expected_chunk_length(input));
    }
}
