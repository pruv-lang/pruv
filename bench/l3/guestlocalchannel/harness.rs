#[path = "lane.rs"]
mod lane;

use std::io::{self, BufRead};

fn main() {
    for row in io::stdin().lock().lines() {
        let row = row.unwrap();
        let bytes: Vec<u8> = row.as_bytes().chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        let text = std::str::from_utf8(&bytes).unwrap();
        println!("{}", lane::guest_local_channel(text));
    }
}
