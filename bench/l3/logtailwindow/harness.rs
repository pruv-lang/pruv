#[path = "@HAND@"]
mod hand;
#[path = "@PORT@"]
mod port;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (request, size) = line.split_once(' ').expect("request and size");
        let request: i64 = request.parse().expect("signed safe integer");
        let size: usize = size.parse().expect("stat byte count");
        let hand_want = hand::tail_want(request);
        let port_want = port::tail_want(request);
        writeln!(output, "{hand_want} {} {port_want} {}",
            hand::tail_length(size, hand_want), port::tail_length(size, port_want))?;
    }
    output.flush()
}
