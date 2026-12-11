#[path = "@MODULE@"]
mod solution;

use solution::{intersects, Rect};
#[cfg(not(intersection_only))]
use solution::same_rect;
use std::io::{self, BufRead, Write};

fn parse_rect(packet: &str) -> Option<Rect> {
    if packet.is_empty() {
        return None;
    }
    let mut fields = packet.split(',').map(|part| part.parse::<i32>().unwrap());
    let rect = Rect {
        x: fields.next().unwrap(),
        y: fields.next().unwrap(),
        width: fields.next().unwrap(),
        height: fields.next().unwrap(),
    };
    assert!(fields.next().is_none());
    Some(rect)
}

fn main() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split('|');
        let previous = fields.next().unwrap();
        let target = parse_rect(fields.next().unwrap());
        let displays: Vec<Rect> = fields.map(|field| parse_rect(field).unwrap()).collect();
        #[cfg(not(intersection_only))]
        write!(output, "{},", same_rect(parse_rect(previous), target))?;
        #[cfg(intersection_only)]
        let _ = previous;
        let visible = target.is_some_and(|rect| {
            displays.iter().any(|bounds| intersects(rect, *bounds))
        });
        write!(output, "{visible}")?;
        if let Some(rect) = target {
            for bounds in displays {
                write!(output, ",{}", intersects(rect, bounds))?;
            }
        }
        writeln!(output)?;
    }
    output.flush()
}
