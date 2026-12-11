#[path = "@MODULE@"]
mod kernel;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let digits = line?;
        writeln!(output, "{}", kernel::luhn(digits.as_bytes()))?;
    }
    output.flush()
}
