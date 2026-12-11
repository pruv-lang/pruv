#![allow(dead_code)]

#[path = "solution.rs"]
mod solution;

use solution::{LayoutMode, wanted};
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        let [top, host_top, height, stride, n, cols, mode, focus] = fields.as_slice() else {
            panic!("invalid fixture: {line}");
        };
        let mode = match *mode {
            "grid" => LayoutMode::Grid,
            "list" => LayoutMode::List,
            _ => panic!("invalid mode: {mode}"),
        };
        let focus = match *focus {
            "-" => None,
            value => Some(value.parse().unwrap()),
        };
        let indices = wanted(
            top.parse().unwrap(),
            host_top.parse().unwrap(),
            height.parse().unwrap(),
            stride.parse().unwrap(),
            n.parse().unwrap(),
            cols.parse().unwrap(),
            mode,
            focus,
        );
        for index in indices {
            write!(out, "{index} ")?;
        }
        writeln!(out)?;
    }
    out.flush()
}
