#[path = "@MODULE@"]
mod solution;

use std::io::{self, BufRead, Write};

fn utf8(hex: &str) -> String {
    assert_eq!(hex.len() % 2, 0);
    let bytes: Vec<_> = (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn main() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split(',').map(utf8);
        let args = fields.next().unwrap();
        let install = fields.next().unwrap();
        let exe = fields.next().unwrap();
        assert!(fields.next().is_none());
        writeln!(output, "{}", solution::mac_args_run_bridge_host(&args, &install, &exe))?;
    }
    output.flush()
}
