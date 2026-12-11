#[path = "@MODULE@"]
mod solution;

use solution::announcement_delay;
use std::io::{self, BufRead, Write};

fn read_cases(inputs: impl BufRead) -> io::Result<Vec<[i64; 3]>> {
    inputs.lines().map(|line| {
        let line = line?;
        let mut fields = line.split_ascii_whitespace().map(|word| word.parse::<i64>().unwrap());
        let case = std::array::from_fn(|_| fields.next().unwrap());
        assert!(fields.next().is_none());
        assert!(case.iter().all(|value| (-1_000_000_000_000_000..=1_000_000_000_000_000).contains(value)));
        Ok(case)
    }).collect()
}

fn check(cases: Vec<[i64; 3]>) -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for [now, first_at, wrote_at] in cases {
        writeln!(out, "{}", announcement_delay(now, first_at, wrote_at))?;
    }
    out.flush()
}

fn main() -> io::Result<()> {
    check(read_cases(io::stdin().lock())?)
}
