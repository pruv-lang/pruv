#[path = r#"@HAND@"#]
mod hand;

use std::fmt::Write as _;
use std::io::{self, BufRead, Write as _};

fn decode(hex: &str) -> String {
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).expect("expected scalar UTF-8 input")
}

fn main() -> io::Result<()> {
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let input = decode(&line?);
        match hand::relative_path(&input) {
            None => writeln!(stdout, "null")?,
            Some(result) => {
                let mut hex = String::with_capacity(1 + result.len() * 2);
                hex.push('+');
                for byte in result.bytes() {
                    write!(hex, "{byte:02x}").unwrap();
                }
                writeln!(stdout, "{hex}")?;
            }
        }
    }
    stdout.flush()
}
