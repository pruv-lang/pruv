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
        let mut fields = line.split_ascii_whitespace();
        let start: usize = fields.next().unwrap().parse().unwrap();
        let units: Vec<u16> = fields.map(|field| field.parse().unwrap()).collect();
        let end = kernel::space_end(&units, start);
        writeln!(output, "{end} {}", u8::from(end > start))?;
    }
    output.flush()
}
