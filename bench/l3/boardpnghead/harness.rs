#[path = "@MODULE@"]
mod solution;

use std::io::{self, BufRead};

fn main() {
    const MAX: usize = 40 * 1024 * 1024;
    let mut max = vec![0u8; MAX];
    let mut over = vec![0u8; MAX + 1];
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (length, hex) = line.split_once(' ').unwrap();
        let length: usize = length.parse().unwrap();
        let mut short = [0u8; 64];
        let bytes = match length {
            MAX => max.as_mut_slice(),
            n if n == MAX + 1 => over.as_mut_slice(),
            n => &mut short[..n],
        };
        for (i, offset) in (0..hex.len()).step_by(2).enumerate() {
            bytes[i] = u8::from_str_radix(&hex[offset..offset + 2], 16).unwrap();
        }
        match solution::png_dimensions(bytes) {
            None => println!("-"),
            Some(size) => println!("{} {}", size.width, size.height),
        }
    }
}
