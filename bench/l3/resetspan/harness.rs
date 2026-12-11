#[cfg(hand)]
#[path = "hand/lib.rs"]
mod solution;
#[cfg(not(hand))]
mod solution;

use std::io::{self, BufRead, BufWriter, Write};

fn decode(text: &str) -> Vec<u16> {
    text.as_bytes()
        .chunks_exact(4)
        .map(|hex| u16::from_str_radix(std::str::from_utf8(hex).unwrap(), 16).unwrap())
        .collect()
}

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (old, new) = line.split_once(':').unwrap();
        let old = decode(old);
        let new = decode(new);
        let span = solution::reset_span(&old, &new);
        let (start, old_end, new_end) = (span.start, span.old_end, span.new_end);
        // Exercise the scalar entry on equal inputs before applying the no-dispatch host policy.
        if old == new {
            assert_eq!((start, old_end, new_end), (old.len(), old.len(), new.len()));
            writeln!(output, "null")?;
        } else {
            let insert = &new[start..new_end];
            let reconstructed: Vec<u16> = old[..start]
                .iter()
                .chain(insert)
                .chain(&old[old_end..])
                .copied()
                .collect();
            writeln!(output, "[{start},{old_end},{new_end},{insert:?},{reconstructed:?}]")?;
        }
    }
    output.flush()
}
