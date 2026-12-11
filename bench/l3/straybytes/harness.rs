use std::io::{self, BufRead, BufWriter, Write};

mod solution;

fn main() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    let mut sizes = Vec::new();
    for line in io::stdin().lock().lines() {
        sizes.clear();
        sizes.extend(line?.split_whitespace().map(|size| size.parse::<i64>().unwrap()));
        writeln!(out, "{}", solution::stray_bytes(&sizes))?;
    }
    Ok(())
}
