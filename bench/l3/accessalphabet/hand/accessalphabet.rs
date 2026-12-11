const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub fn transform(input: &[u8]) -> String {
    let mut output = String::with_capacity(input.len());
    for &byte in input {
        output.push(ALPHABET[usize::from(byte) % ALPHABET.len()] as char);
    }
    output
}
