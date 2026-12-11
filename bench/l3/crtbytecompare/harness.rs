#[path = "@MODULE@"]
mod solution;

use std::io::{self, BufRead, Write};

fn bytes(word: &str) -> Vec<u8> {
    if word == "-" {
        return Vec::new();
    }
    assert_eq!(word.len() % 2, 0);
    (0..word.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect()
}

fn main() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = line.split_whitespace();
        let left = bytes(words.next().unwrap());
        let right = bytes(words.next().unwrap());
        let count = words.next().unwrap().parse::<usize>().unwrap();
        assert!(words.next().is_none() && count <= left.len() && count <= right.len());
        writeln!(output, "{}", solution::compare(&left, &right, count))?;
    }
    output.flush()
}
