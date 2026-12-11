#[path = "@MODULE@"]
mod solution;

use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut tokens = line.split_whitespace();
        let dirty = tokens.next().unwrap().parse::<u8>().unwrap();
        let channels = tokens.next().unwrap().parse::<usize>().unwrap();
        let heights: Vec<u16> = tokens.map(|height| height.parse().unwrap()).collect();
        assert!((1..=32).contains(&channels));
        assert!(!heights.is_empty() && heights.len() % channels == 0);
        assert!(heights.iter().all(|&height| height <= 300));
        let mut cover = [dirty; 300];
        for column in heights.chunks_exact(channels) {
            solution::cover_column(column, &mut cover);
            for count in cover {
                write!(output, "{count:02x}")?;
            }
            writeln!(output)?;
        }
    }
    output.flush()
}
