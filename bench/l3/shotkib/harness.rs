use std::io::{self, BufRead, BufWriter, Write};

mod solution;

fn main() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let bytes = line?.parse::<usize>().unwrap();
        writeln!(out, "{}", solution::shot_kib(bytes))?;
    }
    Ok(())
}
