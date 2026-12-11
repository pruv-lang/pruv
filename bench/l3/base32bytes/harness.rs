// Transport stays in the judge. Both entries borrow the same input line.
#[path = "hand/base32bytes.rs"]
mod hand;
#[cfg(generated)]
#[path = "generated.rs"]
mod generated;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    #[cfg(generated)]
    let decode = generated::decode_base32;
    #[cfg(not(generated))]
    let decode = hand::decode_base32;

    let mut output = BufWriter::new(io::stdout().lock());
    for spelling in io::stdin().lock().lines() {
        for byte in decode(&spelling?) {
            write!(output, "{byte:02x}")?;
        }
        writeln!(output)?;
    }
    output.flush()
}
