#[path = "@MODULE@"]
mod implementation;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_whitespace();
        let fast = match fields.next().unwrap() {
            "0" => false,
            "1" => true,
            _ => panic!("invalid fast flag"),
        };
        let same = fields.next().unwrap().parse().unwrap();
        let now = fields.next().unwrap().parse().unwrap();
        let input_at = fields.next().unwrap().parse().unwrap();
        writeln!(out, "{}", implementation::relay_delay(fast, same, now, input_at))?;
    }
    out.flush()
}
