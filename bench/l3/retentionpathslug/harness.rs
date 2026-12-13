#[cfg_attr(not(generated), path = "hand/retentionpathslug.rs")]
#[cfg_attr(generated, path = "solution.rs")]
mod implementation;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let hex = line?;
        assert_eq!(hex.len() % 2, 0);
        let bytes: Vec<_> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let input = std::str::from_utf8(&bytes).unwrap();
        for byte in implementation::transform(input).as_str().bytes() {
            write!(output, "{byte:02x}")?;
        }
        writeln!(output)?;
    }
    output.flush()
}
