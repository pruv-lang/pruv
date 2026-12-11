use std::io::{self, BufRead, BufWriter, Write};

mod lane {
    include!(env!("AIG_LANE_SOURCE"));
}

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let hex = line?;
        let pairs = hex.as_bytes().chunks_exact(2);
        assert!(pairs.remainder().is_empty(), "odd-length fixture hex");
        let bytes: Vec<u8> = pairs
            .map(|pair| {
                let digits = std::str::from_utf8(pair).expect("fixture hex must be ASCII");
                u8::from_str_radix(digits, 16).expect("invalid fixture hex")
            })
            .collect();
        let decoded = std::str::from_utf8(&bytes).expect("fixture must be predecoded UTF-8");
        writeln!(output, "{}", lane::replacement_count(decoded))?;
    }
    output.flush()
}
