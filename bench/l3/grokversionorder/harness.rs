use std::io::{self, BufRead, BufWriter, Write};

#[path = "@IMPL@"]
mod implementation;

fn components(input: &str) -> Vec<f64> {
    input
        .split_whitespace()
        .map(|value| f64::from_bits(u64::from_str_radix(value, 16).unwrap()))
        .collect()
}

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (installed, minimum) = line.split_once('|').unwrap();
        let result = implementation::older(&components(installed), &components(minimum));
        writeln!(output, "{}", u8::from(result))?;
    }
    output.flush()
}
