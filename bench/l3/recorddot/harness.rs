#[cfg(not(generated))]
mod hand;
#[cfg(generated)]
mod generated;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    #[cfg(not(generated))]
    let rasterize = hand::record_dot;
    #[cfg(generated)]
    let rasterize = generated::record_dot;

    let mut out = BufWriter::new(io::stdout().lock());
    let mut first = rasterize();
    assert_eq!(first.len(), 4096);
    out.write_all(&first)?;
    for (i, line) in io::stdin().lock().lines().enumerate() {
        let offset: usize = line?.parse().expect("offset");
        if i % 257 == 0 {
            first[offset] ^= 255;
            let second = rasterize();
            assert_eq!(second.len(), 4096);
            assert_ne!(first[offset], second[offset], "fresh ownership at {offset}");
            first[offset] ^= 255;
            assert_eq!(first, second, "rerender at observation {i}");
            first = second;
        }
        out.write_all(&[first[offset]])?;
    }
    out.flush()
}
