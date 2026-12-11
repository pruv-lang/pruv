use std::io::{self, BufRead, Write};

#[path = "@MODULE@"]
mod port;

fn decode(hex: &str) -> Vec<u8> {
    hex.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn main() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let fields: Vec<_> = line.split('|').collect();
        let [body, fill, chunk, read] = fields.try_into().unwrap();
        let mut body = decode(body);
        let chunk = decode(chunk);
        let fill: usize = fill.parse().unwrap();
        let read: usize = read.parse().unwrap();
        let count = port::copy_body_fragment(&mut body, fill, &chunk, read);
        write!(out, "{}|{}|{}|", count, fill + count, read + count).unwrap();
        for byte in body {
            write!(out, "{byte:02x}").unwrap();
        }
        writeln!(out).unwrap();
    }
}
