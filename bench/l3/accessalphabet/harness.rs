#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod port;

use std::io::{self, BufRead, Write};

fn port_transform(input: &[u8]) -> String {
    let output = port::transform(input);
    #[cfg(pruv_llvm)]
    let output = output.into_string();
    output
}

fn main() {
    let transform = match std::env::args().nth(1).as_deref() {
        Some("hand") => hand::transform,
        Some("port") => port_transform,
        _ => panic!("expected hand or port"),
    };
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        assert_eq!(line.len(), 32, "expected sixteen hex-encoded bytes");
        let input: [u8; 16] =
            std::array::from_fn(|i| u8::from_str_radix(&line[i * 2..i * 2 + 2], 16).unwrap());
        writeln!(stdout, "{}", transform(&input)).unwrap();
    }
}
