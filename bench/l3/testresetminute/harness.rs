use std::io::{self, BufRead, BufWriter, Write};

#[path = "@IMPL@"]
mod implementation;

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let now: i64 = line?.parse().unwrap();
        writeln!(output, "{}", implementation::reset_minute(now))?;
    }
    output.flush()
}
