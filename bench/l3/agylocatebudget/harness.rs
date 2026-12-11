#[cfg(generated)]
mod kernel {
    include!(env!("PIECE_BINDING"));
}
#[cfg(not(generated))]
#[path = "hand.rs"]
mod kernel;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_ascii_whitespace().map(|field| field.parse::<i64>().unwrap());
        let timeout = fields.next().unwrap();
        let start = fields.next().unwrap();
        let now = fields.next().unwrap();
        assert!(fields.next().is_none());
        writeln!(output, "{}", kernel::locate_budget(timeout, start, now))?;
    }
    output.flush()
}
