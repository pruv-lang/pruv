#![allow(dead_code)]

#[cfg(hand_only)]
#[path = "hand/projectoverflow.rs"]
mod implementation;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod implementation;

use implementation::Visibility;
use std::io::{self, BufRead, Write};
use std::mem::{align_of, offset_of, size_of};

fn main() -> io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--layout") {
        println!("{} {} {} {}", size_of::<Visibility>(), align_of::<Visibility>(),
                 offset_of!(Visibility, tail_folded), offset_of!(Visibility, more_hidden));
        return Ok(());
    }
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_ascii_whitespace();
        let active = fields.next().unwrap().parse::<isize>().unwrap();
        let active = if active == -1 { None } else { Some(usize::try_from(active).unwrap()) };
        let [width, gap, more, tail] = std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
        let widths: Vec<f64> = fields.map(|field| field.parse().unwrap()).collect();
        #[cfg(not(llvm_bridge))]
        let result = implementation::visibility(&widths, active, width, gap, more, tail);
        #[cfg(llvm_bridge)]
        let result = implementation::visibility_abi(
            &widths, active.is_some(), active.unwrap_or(0), width, gap, more, tail,
        );
        writeln!(output, "{} {}", u8::from(result.tail_folded), u8::from(result.more_hidden))?;
    }
    output.flush()
}
