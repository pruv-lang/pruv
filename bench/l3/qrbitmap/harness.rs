#[path = "hand/qrbitmap.rs"]
mod hand;

use std::io::{self, Read};

fn read_u32(input: &mut &[u8]) -> usize {
    let (word, rest) = input.split_at(4);
    *input = rest;
    u32::from_le_bytes(word.try_into().unwrap()) as usize
}

fn main() -> io::Result<()> {
    let mut storage = Vec::new();
    io::stdin().read_to_end(&mut storage)?;
    let mut input = storage.as_slice();
    let mut accepted = 0;
    let mut rejected = 0;

    while !input.is_empty() {
        let width = read_u32(&mut input);
        let height = read_u32(&mut input);
        let input_len = read_u32(&mut input);
        let output_len = read_u32(&mut input);
        let (bitmap, rest) = input.split_at(input_len);
        let (expected, rest) = rest.split_at(output_len);
        input = rest;

        let byte_len = width * height * 4;
        if width == 0 || height == 0 || bitmap.len() < byte_len {
            assert!(expected.is_empty());
            rejected += 1;
            continue;
        }

        let actual = hand::rgba_from_bgra(bitmap, width, height);
        assert_eq!(actual.len(), byte_len);
        assert_eq!(expected.len(), byte_len);
        if let Some(at) = actual.iter().zip(expected).position(|(a, b)| a != b) {
            panic!("case {accepted}: byte {at} differs ({width} by {height})");
        }
        accepted += 1;
    }

    println!("hand: {accepted} complete RGBA buffers matched; {rejected} caller rejections");
    Ok(())
}
