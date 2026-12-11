use std::io::{self, BufRead, BufWriter, Write};

#[cfg(not(generated))]
#[path = "hand/chrometextend.rs"]
mod solution;
#[cfg(generated)]
mod solution {
    include!(env!("PIECE_BINDING"));
}

fn main() {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (ids, hex) = line.split_once(' ').unwrap();
        if ids == "11" && !hex.is_empty() {
            let units: Vec<u16> = hex
                .as_bytes()
                .chunks_exact(4)
                .map(|word| {
                    let word = std::str::from_utf8(word).unwrap();
                    u16::from_le_bytes([
                        u8::from_str_radix(&word[..2], 16).unwrap(),
                        u8::from_str_radix(&word[2..], 16).unwrap(),
                    ])
                })
                .collect();
            let mut from = 0;
            while from < units.len() {
                let to = solution::chunk_end(&units, from);
                assert!(from < to && to <= units.len() && to - from <= 4000);
                for unit in &units[from..to] {
                    for byte in unit.to_le_bytes() {
                        write!(output, "{byte:02x}").unwrap();
                    }
                }
                write!(output, ";").unwrap();
                from = to;
            }
        }
        writeln!(output).unwrap();
    }
}
