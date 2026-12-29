//! One case of bench/vt in one process. Build with --cfg hand for the hand Rust, without it for pkgs/vt.
//! Arguments: data file, cols, rows, other cols, resizes, snapshots, sessions, "time" or "once".
use std::hint::black_box;
use std::time::{Duration, Instant};

#[cfg(not(hand))]
#[path = "generated.rs"]
mod imp;
#[cfg(hand)]
#[path = "hand.rs"]
mod imp;

// FNV-1a over the result, so that both sides can be shown to have produced the same bytes.
fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let n: Vec<i64> = args[2..8].iter().map(|a| a.parse().unwrap()).collect();
    let once = args[8] == "once";
    let (mut runs, mut spent, mut result) = (0u32, Duration::ZERO, Vec::new());
    while runs == 0 || (!once && (runs < 3 || spent.as_millis() < 250)) {
        result.clear();
        result.shrink_to_fit();
        let start = Instant::now();
        result = imp::work(black_box(&data[..]), n[0], n[1], n[2], n[3], n[4], n[5]);
        spent += start.elapsed();
        runs += 1;
    }
    println!("{} {:x} {}", spent.as_nanos() as f64 / runs as f64, digest(&result), result.len());
}
