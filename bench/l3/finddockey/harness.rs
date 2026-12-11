#[path = "lane.rs"]
mod lane;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    let mut stdout = BufWriter::new(io::stdout().lock());
    for (index, row) in io::stdin().lock().lines().enumerate() {
        let row = row?;
        assert_eq!(row.len() % 2, 0, "input fixture {index} has odd hex length");
        let input: Vec<u8> = row
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| {
                let hex = std::str::from_utf8(pair).expect("fixture hex");
                u8::from_str_radix(hex, 16).expect("fixture byte")
            })
            .collect();
        let url = std::str::from_utf8(&input).expect("fixture URL");
        let key = lane::doc_of(url);
        for byte in key.bytes() {
            write!(stdout, "{byte:02x}")?;
        }
        let alias = if key.as_ptr() == url.as_ptr() {
            "same"
        } else {
            "different"
        };
        writeln!(stdout, "\t{alias}")?;
    }
    stdout.flush()
}
