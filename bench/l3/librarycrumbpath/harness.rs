#[path = "hand/librarycrumbpath.rs"]
mod hand;

use std::fmt::Write;
use std::io::{self, BufRead, BufWriter, Write as IoWrite};

fn decode(hex: &str) -> String {
    let bytes = hex.as_bytes().chunks_exact(2).map(|pair| {
        u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
    }).collect();
    assert_eq!(hex.len() % 2, 0);
    String::from_utf8(bytes).unwrap()
}

fn encode(text: &str) -> String {
    let mut hex = String::with_capacity(2 * text.len());
    for byte in text.bytes() {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

fn main() -> io::Result<()> {
    let mut stdout = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (path, count) = line.split_once('\t').unwrap();
        let path = decode(path);
        let count = count.parse().unwrap();
        let info = hand::split_path(&path);
        write!(stdout, "{}\t{}\t{}", info.sep, u8::from(info.absolute), info.parts.len())?;
        for part in &info.parts {
            write!(stdout, "\t{}", encode(part))?;
        }
        writeln!(stdout, "\t{}\t{}", encode(&hand::join_prefix(&info, count)),
            encode(&hand::folder_of_path(&path)))?;
    }
    stdout.flush()
}
