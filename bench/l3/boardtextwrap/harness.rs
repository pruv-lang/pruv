use board_metrics::MetricsContext;
use std::io::{self, BufRead, BufWriter, Write};

mod implementation;

fn from_hex(text: &str) -> String {
    let bytes = (0..text.len())
        .step_by(2)
        .map(|offset| u8::from_str_radix(&text[offset..offset + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn write_strings(out: &mut impl Write, strings: &[String]) -> io::Result<()> {
    write!(out, "{}", strings.len())?;
    for value in strings {
        write!(out, ":")?;
        for byte in value.bytes() {
            write!(out, "{byte:02x}")?;
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut stdout = BufWriter::new(io::stdout().lock());
    for row in io::stdin().lock().lines() {
        let row = row?;
        let (width, text) = row.split_once('\t').unwrap();
        let text = from_hex(text);
        let ctx = MetricsContext::default();
        let lines = implementation::wrap_lines(&ctx, &text, width.parse().unwrap());
        write_strings(&mut stdout, &lines)?;
        write!(stdout, "\t")?;
        write_strings(&mut stdout, &ctx.take_queries())?;
        writeln!(stdout)?;
    }
    stdout.flush()
}
