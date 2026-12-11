use std::io::{self, BufRead, BufWriter, Write};

#[cfg(not(generated))]
#[path = "hand/hookprunethreshold.rs"]
mod solution;
#[cfg(generated)]
mod solution {
    include!(env!("PIECE_BINDING"));
}

fn main() {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let live = line.unwrap().parse::<usize>().unwrap();
        writeln!(output, "{}", solution::next_prune_at(live)).unwrap();
    }
}
