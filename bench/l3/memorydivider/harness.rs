use std::io::{self, BufRead, BufWriter, Write};

#[cfg(verified)]
#[path = "@GENERATED@"]
mod generated;
#[cfg(not(verified))]
#[path = "hand/memorydivider.rs"]
mod hand;

#[cfg(verified)]
use generated::is_boundary;
#[cfg(not(verified))]
use hand::is_boundary;

fn main() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let units: Vec<u16> = line?
            .split_ascii_whitespace()
            .map(|word| u16::from_str_radix(word, 16).expect("hexadecimal UTF-16 code unit"))
            .collect();
        writeln!(out, "{}", is_boundary(&units))?;
    }
    out.flush()
}
