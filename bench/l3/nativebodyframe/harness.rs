use std::io::{self, Read, Write};

#[cfg(hand)]
#[path = "hand/nativebodyframe.rs"]
mod solution;
#[cfg(not(hand))]
#[path = "solution.rs"]
mod solution;

fn main() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut count = [0; 4];
    input.read_exact(&mut count)?;
    for _ in 0..u32::from_le_bytes(count) {
        let mut size = [0; 4];
        input.read_exact(&mut size)?;
        let mut body = vec![0; u32::from_le_bytes(size) as usize];
        input.read_exact(&mut body)?;
        output.write_all(&solution::frame_of(&body))?;
    }
    output.flush()
}
