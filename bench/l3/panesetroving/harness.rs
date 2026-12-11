#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod port;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (rows, requested) = line.split_once(' ').expect("row count and signed index");
        let rows: usize = rows.parse().expect("row count");
        let requested: i64 = requested.parse().expect("signed requested index");
        writeln!(output, "{} {}", hand::roving_index(rows, requested),
            port::roving_index(rows, requested))?;
    }
    output.flush()
}
