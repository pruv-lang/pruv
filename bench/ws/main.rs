//! One case of bench/ws in one process. Build with --cfg hand for the hand Rust, without it for pkgs/ws.
//! Arguments: data file, "drain", "write" or "queue", piece bytes, deflate 0/1, masked 0/1.
use std::hint::black_box;
use std::time::{Duration, Instant};

#[cfg(not(hand))]
#[path = "generated.rs"]
mod imp;
#[cfg(hand)]
mod flate;
#[cfg(hand)]
#[path = "hand.rs"]
mod imp;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (file, op) = (&args[1], args[2].as_str());
    let piece: i64 = args[3].parse().unwrap();
    let (deflate, masked) = (args[4] == "1", args[5] == "1");
    let data = std::fs::read(file).unwrap();
    let mut work = if op == "drain" { data.clone() } else { Vec::new() };
    let (mut runs, mut spent, mut result) = (0u32, Duration::ZERO, 0i64);
    while runs < 3 || spent.as_millis() < 250 {
        // unmasking is in place, so every pass needs the stream as it arrived; the copy is not timed
        if op == "drain" { work.copy_from_slice(&data); }
        let start = Instant::now();
        result = match op {
            "drain" => imp::drain(black_box(&mut work[..]), deflate, masked),
            "write" => imp::write_all(black_box(&data[..]), piece, 0x37fa213d),
            _ => imp::queue_all(black_box(&data[..]), piece, deflate),
        };
        spent += start.elapsed();
        assert!(black_box(result) >= 0);
        runs += 1;
    }
    println!("{} {result}", spent.as_nanos() as f64 / runs as f64);
}
