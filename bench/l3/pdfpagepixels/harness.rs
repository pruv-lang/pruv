#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::io::{self, BufRead, Write};

fn bytes(hex: &str) -> Vec<u8> {
    if hex == "-" {
        return Vec::new();
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

fn main() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut parts = line.split_ascii_whitespace();
        match parts.next().unwrap() {
            "p" => {
                let empty = parts.next().unwrap() == "1";
                let width = parts.next().unwrap().parse().unwrap();
                let height = parts.next().unwrap().parse().unwrap();
                let pixels = bytes(parts.next().unwrap());
                let hand = hand::painted(empty, width, height, &pixels);
                let port = sol::painted(empty, width, height, &pixels);
                writeln!(output, "{}\t{}", u8::from(hand), u8::from(port))?;
            }
            "t" => {
                let width = parts.next().unwrap().parse().unwrap();
                let height = parts.next().unwrap().parse().unwrap();
                let present = parts.next().unwrap() == "1";
                let bits = u64::from_str_radix(parts.next().unwrap(), 16).unwrap();
                let scale = present.then_some(f64::from_bits(bits));
                let pixels = bytes(parts.next().unwrap());
                match hand::trim_backdrop(width, height, scale, &pixels) {
                    None => writeln!(output, "keep\tunported")?,
                    Some(crop) => writeln!(
                        output, "crop {:016x} {:016x} {:016x} {:016x}\tunported",
                        crop.x.to_bits(), crop.y.to_bits(), crop.width.to_bits(), crop.height.to_bits(),
                    )?,
                }
            }
            _ => panic!("unknown cut"),
        }
    }
    output.flush()
}
