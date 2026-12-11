use std::io::{self, BufRead, Write};

#[path = "@IMPL@"]
mod implementation;

fn main() -> io::Result<()> {
    let input = io::stdin().lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in input.lines() {
        let line = line?;
        let mut fields = line.split_ascii_whitespace();
        let from = fields.next().unwrap().parse::<i64>().unwrap();
        let mut levels: Vec<f64> = fields
            .map(|word| f64::from_bits(u64::from_str_radix(word, 16).unwrap()))
            .collect();
        // The mutation driver can substitute an implementation that sorts in place.
        let result = implementation::median_level(&mut levels, from);
        write!(output, "{:016x}", result.to_bits())?;
        for value in levels {
            write!(output, " {:016x}", value.to_bits())?;
        }
        writeln!(output)?;
    }
    output.flush()
}
