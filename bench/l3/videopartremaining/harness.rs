#[path = "solution.rs"]
mod solution;

use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (total, done) = line.split_once(' ').unwrap();
        writeln!(output, "{}", solution::remaining(total.parse().unwrap(), done.parse().unwrap()))?;
    }
    output.flush()
}
