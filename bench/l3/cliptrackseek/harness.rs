use std::io::{self, BufRead, BufWriter, Write};

#[path = "hand/cliptrackseek.rs"]
mod hand;
#[cfg(port)]
mod port;

#[no_mangle]
#[inline(never)]
pub extern "C" fn clip_seek_hand(x: f64, left: f64, width: f64, duration: f64) -> f64 {
    hand::seek_seconds(x, left, width, duration)
}

#[cfg(port)]
#[no_mangle]
#[inline(never)]
pub extern "C" fn clip_seek_port(x: f64, left: f64, width: f64, duration: f64) -> f64 {
    port::seek_seconds(x, left, width, duration)
}

fn main() -> io::Result<()> {
    let lane = std::env::args().nth(1).unwrap_or_else(|| "hand".into());
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let values: Vec<f64> = line.split_whitespace()
            .map(|word| f64::from_bits(u64::from_str_radix(word, 16).expect("f64 bits")))
            .collect();
        let [x, left, width, duration] = values.try_into().expect("four inputs");
        let result = match lane.as_str() {
            "hand" => clip_seek_hand(x, left, width, duration),
            #[cfg(port)]
            "port" => clip_seek_port(x, left, width, duration),
            _ => panic!("unknown lane"),
        };
        writeln!(out, "{:016x}", result.to_bits())?;
    }
    out.flush()
}
