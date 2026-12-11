#[cfg(not(generated))]
mod hand;
#[cfg(generated)]
mod generated;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    #[cfg(not(generated))]
    use hand::update_exit_delay;
    #[cfg(generated)]
    use generated::update_exit_delay;

    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (sent, now) = line.split_once(' ').expect("timestamp pair");
        let sent = if sent == "none" {
            None
        } else {
            Some(sent.parse::<f64>().expect("sent timestamp"))
        };
        let now = now.parse::<f64>().expect("now timestamp");
        writeln!(out, "{:016x}", update_exit_delay(sent, now).to_bits())?;
    }
    out.flush()
}
