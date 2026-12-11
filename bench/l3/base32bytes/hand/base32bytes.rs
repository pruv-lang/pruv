/// Decode the producer's canonical ASCII spelling into owned bytes.
/// The producer has already checked the alphabet and decoded length.
pub fn decode_base32(input: &str) -> Vec<u8> {
    let mut output = Vec::with_capacity(input.len() * 5 / 8);
    let mut value = 0u16;
    let mut bits = 0u16;

    for &symbol in input.as_bytes() {
        let digit = if symbol >= b'A' {
            symbol - b'A'
        } else {
            symbol - b'2' + 26
        };
        value = (value << 5) | u16::from(digit);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            output.push(((value >> bits) & 0xff) as u8);
            value &= (1 << bits) - 1;
        }
    }
    output
}
