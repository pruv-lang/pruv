use std::io::{self, BufRead, BufWriter, Write};

#[cfg(not(port))]
mod implementation {
    include!(concat!(env!("PIECE_DIR"), "/hand/termreconnectstep.rs"));
}
#[cfg(port)]
mod implementation {
    include!(env!("PIECE_BINDINGS"));
}

#[no_mangle]
#[inline(never)]
pub fn observe_step(backoff: i64, sample: f64) -> (i64, i64) {
    let step = implementation::reconnect_step(backoff, sample);
    (step.delay_ms, step.next_backoff_ms)
}

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (backoff, sample) = line.split_once(' ').unwrap();
        let sample = f64::from_bits(u64::from_str_radix(sample, 16).unwrap());
        let (delay, next) = observe_step(backoff.parse().unwrap(), sample);
        writeln!(output, "{delay} {next}")?;
    }
    output.flush()
}
