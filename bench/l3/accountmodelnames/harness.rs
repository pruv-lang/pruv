#[path = "hand/accountmodelnames.rs"]
mod hand;

use std::io::{self, BufRead, BufWriter, Write};

fn decode(hex: &str) -> String {
    let bytes = hex.as_bytes().chunks_exact(2).map(|pair| {
        u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
    }).collect();
    assert_eq!(hex.len() % 2, 0);
    String::from_utf8(bytes).unwrap()
}

fn main() -> io::Result<()> {
    let mut stdout = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let names = hand::parse_models(&decode(&line?));
        write!(stdout, "{}", names.len())?;
        for name in names {
            write!(stdout, "\t")?;
            for byte in name.bytes() {
                write!(stdout, "{byte:02x}")?;
            }
        }
        writeln!(stdout)?;
    }
    stdout.flush()
}
