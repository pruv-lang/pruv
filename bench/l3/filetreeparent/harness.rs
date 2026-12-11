#[path = "lane.rs"]
mod lane;

use std::io::{self, BufRead, BufWriter, Write};

fn unhex(hex: &str) -> String {
    let bytes = hex
        .as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (wire, end) = line.split_once('\t').unwrap();
        let mut path = unhex(wire);
        // Even empty input has a distinct backing buffer for the alias check.
        path.reserve(1);
        #[cfg(not(prefix_control))]
        let prefix = {
            let _ = end;
            lane::dirname(&path)
        };
        #[cfg(prefix_control)]
        let prefix = lane::prefix_at(&path, end.parse::<usize>().unwrap());
        for byte in prefix.bytes() {
            write!(output, "{byte:02x}")?;
        }
        writeln!(output, "\t{}", u8::from(std::ptr::eq(prefix.as_ptr(), path.as_ptr())))?;
    }
    output.flush()
}
