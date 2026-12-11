use std::io::{self, BufRead, BufWriter, Write};

mod hand {
    include!(concat!(env!("PIECE_DIR"), "/hand/clipmidpoints.rs"));
}
#[cfg(port)]
mod port {
    include!(env!("PIECE_BINDINGS"));
}

fn decode(bits: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(bits, 16).unwrap())
}

fn main() -> io::Result<()> {
    #[cfg(port)]
    let clip_midpoints = port::clip_midpoints;
    #[cfg(not(port))]
    let clip_midpoints = hand::clip_midpoints;

    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let fields: Vec<_> = line.split_whitespace().collect();
        let [from, to, count] = fields.as_slice() else { panic!("expected three fields") };
        let count = if *count == "-" { None } else { Some(decode(count)) };
        let times = clip_midpoints(decode(from), decode(to), count);
        for (index, time) in times.into_iter().enumerate() {
            if index > 0 {
                write!(output, " ")?;
            }
            write!(output, "{time}")?;
        }
        writeln!(output)?;
    }
    output.flush()
}
