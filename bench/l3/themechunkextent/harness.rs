use std::io::{self, BufRead, BufWriter, Write};

mod solution;

fn main() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (total, offset) = line.split_once(' ').unwrap();
        let length = solution::chunk_len(total.parse().unwrap(), offset.parse().unwrap());
        writeln!(out, "{length}")?;
    }
    Ok(())
}
