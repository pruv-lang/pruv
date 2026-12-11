#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::io::{self, BufRead, Write};

fn code_points(predicate: impl Fn(char) -> bool) -> String {
    (0..=0x10ffff)
        .filter_map(char::from_u32)
        .filter(|&ch| predicate(ch))
        .map(|ch| format!("{:x}", u32::from(ch)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(
        out,
        "{}\t{}",
        code_points(hand::ecmascript_whitespace),
        code_points(|ch| sol::is_whitespace(i64::from(u32::from(ch)))),
    )?;
    for line in io::stdin().lock().lines() {
        let line = line?;
        let decoded: Vec<_> = (0..line.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&line[i..i + 2], 16).unwrap())
            .collect();
        let text = std::str::from_utf8(&decoded).unwrap();
        for byte in hand::quoted(text).bytes() {
            write!(out, "{byte:02x}")?;
        }
        writeln!(out)?;
    }
    out.flush()
}
