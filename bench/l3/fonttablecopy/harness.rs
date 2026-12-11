use std::io::{self, BufRead, BufWriter, Write};

#[path = "hand/fonttablecopy.rs"]
mod hand;
#[cfg(generated)]
mod solution {
    include!(env!("PIECE_BINDING"));
}

fn unhex(word: &str) -> Vec<u8> {
    if word == "-" {
        return Vec::new();
    }
    word.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn main() {
    #[cfg(not(generated))]
    let copy = hand::copy_table_chunk;
    #[cfg(generated)]
    let copy = solution::copy_table_chunk;

    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_ascii_whitespace();
        let count: usize = words.next().unwrap().parse().unwrap();
        let mut tables: Vec<_> = (0..count)
            .map(|_| {
                let start: usize = words.next().unwrap().parse().unwrap();
                (start, unhex(words.next().unwrap()))
            })
            .collect();
        while let Some(start) = words.next() {
            let chunk_start = start.parse().unwrap();
            let chunk = unhex(words.next().unwrap());
            for (table_start, table) in &mut tables {
                copy(*table_start, table, chunk_start, &chunk);
            }
        }
        for (_, table) in tables {
            for byte in table {
                write!(output, "{byte:02x}").unwrap();
            }
            write!(output, ";").unwrap();
        }
        writeln!(output).unwrap();
    }
}
