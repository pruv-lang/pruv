use std::io::{self, BufRead, BufWriter, Write};

#[path = "hand/revisionorder.rs"]
mod hand;

fn main() -> io::Result<()> {
    let variant = std::env::args().nth(1).unwrap_or_else(|| "hand".into());
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let mut values: Vec<i64> = line?
            .split_whitespace()
            .map(|word| word.parse().expect("revision"))
            .collect();
        match variant.as_str() {
            "hand" => hand::order_revisions(&mut values),
            "lexical" => values.sort_by_key(|b| std::cmp::Reverse(b.to_string())),
            "ascending" => values.sort(),
            "dedup" => {
                hand::order_revisions(&mut values);
                values.dedup();
            }
            _ => panic!("unknown variant"),
        }
        for (i, value) in values.iter().enumerate() {
            if i != 0 {
                write!(out, " ")?;
            }
            write!(out, "{value}")?;
        }
        writeln!(out)?;
    }
    out.flush()
}
