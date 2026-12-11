use std::io::{self, Read, Write};

#[cfg(hand)]
#[path = "hand/importfilematch.rs"]
mod solution;
#[cfg(not(hand))]
#[path = "solution.rs"]
mod solution;

use solution::{matches_file, same_entry, FileIdentity, Metadata, Observation};

fn byte(input: &mut impl Read) -> io::Result<u8> {
    let mut bytes = [0; 1];
    input.read_exact(&mut bytes)?;
    Ok(bytes[0])
}

fn number(input: &mut impl Read) -> io::Result<f64> {
    let mut bytes = [0; 8];
    input.read_exact(&mut bytes)?;
    Ok(f64::from_le_bytes(bytes))
}

fn metadata(input: &mut impl Read) -> io::Result<Metadata> {
    Ok(Metadata {
        dev: number(input)?,
        ino: number(input)?,
        size: number(input)?,
        mtime_ms: number(input)?,
    })
}

fn main() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut count = [0; 4];
    input.read_exact(&mut count)?;
    for _ in 0..u32::from_le_bytes(count) {
        let expected = FileIdentity {
            target: metadata(&mut input)?,
            entry: metadata(&mut input)?,
            symbolic_link: byte(&mut input)? != 0,
        };
        let info = Observation {
            metadata: metadata(&mut input)?,
            regular_file: byte(&mut input)? != 0,
            symbolic_link: byte(&mut input)? != 0,
        };
        output.write_all(&[
            u8::from(matches_file(&expected, &info)),
            u8::from(same_entry(&expected, &info)),
        ])?;
    }
    output.flush()
}
