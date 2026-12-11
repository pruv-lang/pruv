#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod port;

use std::io::{self, BufRead, BufWriter, Write};

fn decode(input: &str) -> String {
    let bytes: Vec<u8> = (0..input.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&input[at..at + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn write_hex(output: &mut impl Write, value: &str) -> io::Result<()> {
    for byte in value.bytes() {
        write!(output, "{byte:02x}")?;
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for row in io::stdin().lock().lines() {
        let source = decode(&row?);
        write_hex(&mut output, &hand::scene_csp(&source))?;
        output.write_all(b"\t")?;
        write_hex(&mut output, &port::scene_csp(&source))?;
        output.write_all(b"\n")?;
    }
    output.flush()
}
