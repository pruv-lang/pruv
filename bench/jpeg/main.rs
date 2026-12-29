//! One case of bench/jpeg in one process. Build with --cfg hand for the hand Rust, or
//! without for pkgs/jpeg. Arguments:
//!   decode FILE MILLIS | encode FILE W H CHANNELS QUALITY MILLIS | idle
//! MILLIS 0 runs one pass (for peak memory). Prints nanoseconds per pass, the
//! output length, a hash of the output of the last pass and, on Linux, the peak
//! resident bytes (else 0).
use std::hint::black_box;
use std::time::Instant;

const MAX_PIXELS: u32 = 100_000_000;

#[cfg(not(hand))]
mod generated;
#[cfg(not(hand))]
mod imp {
    pub fn decode(data: &[u8]) -> Result<Vec<u8>, String> {
        crate::generated::decode(data, crate::MAX_PIXELS as i64).map(|i| i.rgb).map_err(|e| format!("{e:?}"))
    }
    pub fn encode(pixels: &[u8], channels: u32, w: u32, h: u32, quality: u32) -> Vec<u8> {
        crate::generated::encode(pixels, channels as i64, w as i64, h as i64, quality as i64)
    }
}

#[cfg(hand)]
mod hand;
#[cfg(hand)]
mod imp {
    pub fn decode(data: &[u8]) -> Result<Vec<u8>, String> {
        crate::hand::decode(data, crate::MAX_PIXELS as usize).map(|i| i.rgb).map_err(|e| format!("{e:?}"))
    }
    pub fn encode(pixels: &[u8], channels: u32, w: u32, h: u32, quality: u32) -> Vec<u8> {
        crate::hand::encode(pixels, channels as usize, w as usize, h as usize, quality)
    }
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// Linux hands a child the peak of the process that started it, so the program
/// reads its own.
fn peak() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status.lines().find_map(|l| l.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse::<u64>().ok())
        .map_or(0, |kb| kb * 1024)
}

fn measure(millis: u128, mut pass: impl FnMut() -> Result<Vec<u8>, String>) {
    let start = Instant::now();
    let mut runs = 0u32;
    let out = loop {
        let out = pass();
        black_box(&out);
        runs += 1;
        if millis == 0 || (runs >= 3 && start.elapsed().as_millis() >= millis) { break out; }
    };
    let ns = start.elapsed().as_nanos() as f64 / runs as f64;
    match out {
        Ok(bytes) if millis == 0 => println!("{ns} {} - {}", bytes.len(), peak()),
        Ok(bytes) => println!("{ns} {} {:x} {}", bytes.len(), hash(&bytes), peak()),
        Err(e) => println!("{ns} 0 {e} {}", peak()),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let number = |i: usize| args[i].parse::<u32>().unwrap();
    match args[1].as_str() {
        "decode" => {
            let data = std::fs::read(&args[2]).unwrap();
            measure(number(3) as u128, || imp::decode(black_box(&data)));
        }
        "encode" => {
            let pixels = std::fs::read(&args[2]).unwrap();
            let (w, h, channels, quality) = (number(3), number(4), number(5), number(6));
            measure(number(7) as u128, || Ok(imp::encode(black_box(&pixels), channels, w, h, quality)));
        }
        _ => println!("0 0 - {}", peak()),
    }
}
