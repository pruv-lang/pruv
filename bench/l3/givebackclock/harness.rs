#[path = "@MODULE@"]
mod kernel;

use kernel::{remain, Countdown};
use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (at, now) = line.split_once(' ').expect("deadline and clock");
        let at = if at == "-" {
            None
        } else {
            Some(at.parse().expect("deadline in milliseconds"))
        };
        let now = now.parse().expect("clock in milliseconds");
        match remain(at, now) {
            Countdown::Missing => writeln!(output, "missing")?,
            Countdown::Soon => writeln!(output, "soon")?,
            Countdown::Seconds(s) => writeln!(output, "sec {s}")?,
            Countdown::MinSec(m, s) => writeln!(output, "minSec {m} {s}")?,
        }
    }
    output.flush()
}
