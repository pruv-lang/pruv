#[path = "@MODULE@"]
mod solution;

use solution::{destination, should_observe, Key, Modifiers};
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = line.split_whitespace();
        let key = match words.next().unwrap() {
            "down" => Key::Down,
            "up" => Key::Up,
            "other" => Key::Other,
            word => panic!("invalid fixture key: {word}"),
        };
        let bits = words.next().unwrap().parse::<u8>().unwrap();
        let modifiers = Modifiers {
            alt: bits & 1 != 0,
            ctrl: bits & 2 != 0,
            meta: bits & 4 != 0,
            shift: bits & 8 != 0,
        };
        if should_observe(key, modifiers) {
            write!(output, "body active")?;
            let active = words.next().unwrap();
            let eligible = matches!(active, "body" | "row");
            let (count, current) = if eligible {
                write!(output, " query")?;
                let count = words.next().unwrap().parse::<usize>().unwrap();
                let current = match words.next().unwrap() {
                    "-" => None,
                    position => Some(position.parse::<usize>().unwrap()),
                };
                (count, current)
            } else {
                (0, None)
            };
            if let Some(index) = destination(key, eligible, count, current) {
                write!(output, " prevent focus:row-{index}")?;
            }
        }
        writeln!(output)?;
    }
    output.flush()
}
