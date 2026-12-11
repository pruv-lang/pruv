#[path = "hand/lib.rs"]
mod solution;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let token: Vec<u16> = line
            .as_bytes()
            .chunks_exact(4)
            .map(|hex| u16::from_str_radix(std::str::from_utf8(hex).unwrap(), 16).unwrap())
            .collect();
        writeln!(output, "{}", solution::is_assignment(&token))?;
    }
    output.flush()
}
