mod hand;

use hand::{covered, Document, Rect, Style};
use std::io::{self, BufRead, Write};

fn rect(parts: &mut std::str::SplitWhitespace<'_>) -> Rect {
    let mut number = || parts.next().unwrap().parse::<f64>().unwrap();
    Rect {
        left: number(), top: number(), right: number(), bottom: number(),
        width: number(), height: number(),
    }
}

fn main() -> io::Result<()> {
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut parts = line.split_whitespace();
        let stage = rect(&mut parts);
        let count = parts.next().unwrap().parse::<usize>().unwrap();
        let document = Document::new((0..count).map(|_| {
            let bounds = rect(&mut parts);
            let display = match parts.next().unwrap() {
                "block" => "block",
                "none" => "none",
                token => panic!("unexpected display {token}"),
            };
            let visibility = match parts.next().unwrap() {
                "visible" => "visible",
                "hidden" => "hidden",
                "collapse" => "collapse",
                token => panic!("unexpected visibility {token}"),
            };
            let opacity = parts.next().unwrap().to_owned();
            let detached = parts.next().unwrap() == "1";
            (bounds, Style { display, visibility, opacity }, detached)
        }));
        assert!(parts.next().is_none());
        let answer = covered(&document, stage);
        writeln!(stdout, "{answer}\t{}", document.take_trace().join("|"))?;
    }
    stdout.flush()
}
