#[path = "@MODULE@"]
mod solution;

use solution::{scroll_verdict, Verdict};
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut values = line.split_whitespace().map(|word| {
            f64::from_bits(u64::from_str_radix(word, 16).unwrap())
        });
        let [top, last, height, client] = std::array::from_fn(|_| values.next().unwrap());
        assert!(values.next().is_none());
        assert!([top, last, height, client].into_iter().all(f64::is_finite));
        match scroll_verdict(top, last, height, client) {
            Verdict::Release => writeln!(output, "release")?,
            Verdict::Snap(target) => writeln!(output, "snap {:016x}", target.to_bits())?,
            Verdict::Ease(target) => writeln!(output, "ease {:016x}", target.to_bits())?,
        }
    }
    output.flush()
}
