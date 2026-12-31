//! One case of bench/archive in one process. Build with --cfg hand for the hand Rust,
//! or without it for pkgs/archive (through tests/archive/probe.pruv).
//! Arguments: the archive, "zip", "tar" or "links" (a tar with symbolic links), the size of the output.
use std::hint::black_box;
use std::time::Instant;

#[cfg(not(hand))]
mod generated;
#[cfg(not(hand))]
use generated as imp;

#[cfg(hand)]
#[path = "flate_hand.rs"]
mod flate;
#[cfg(hand)]
mod hand;
#[cfg(hand)]
use hand as imp;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let dump: fn(&mut [u8], &[u8], i64, i64) -> i64 = match args[2].as_str() {
        "zip" => imp::zip_dump,
        "tar" => imp::tar_dump,
        _ => imp::link_dump,
    };
    let mut out = vec![0u8; args[3].parse().unwrap()];
    let mut runs = 0u32;
    let mut made = 0;
    let start = Instant::now();
    while runs < 3 || start.elapsed().as_millis() < 250 {
        made = dump(&mut out, black_box(&data), 1 << 40, 65536);
        assert_eq!(made, out.len() as i64);
        black_box(&out);
        runs += 1;
    }
    let ns = start.elapsed().as_nanos() as f64 / runs as f64;
    let sum = out.chunks(4096).fold(0u64, |a, c| a.wrapping_mul(31).wrapping_add(c.iter().map(|&b| b as u64).sum()));
    println!("{ns} {made} {sum}");
}
