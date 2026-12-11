// The only permitted non-ASCII scalars are ECMAScript whitespace.
// Inspect just enough of the next UTF-8 encoding to decide whether to advance.
fn tail_width(bytes: &[u8], i: usize) -> usize {
    let first = bytes[i];
    if matches!(first, b'\t'..=b'\r' | b' ' | b'"' | b'\'' | b')' | b',' | b';' | b']' | b'`' | b'}') {
        return 1;
    }
    if first < 128 || i + 1 >= bytes.len() {
        return 0;
    }
    let second = bytes[i + 1];
    if (first, second) == (0xC2, 0xA0) {
        return 2;
    }
    if i + 2 >= bytes.len() {
        return 0;
    }
    match (first, second, bytes[i + 2]) {
        (0xE1, 0x9A, 0x80)
        | (0xE2, 0x80, 0x80..=0x8A | 0xA8 | 0xA9 | 0xAF)
        | (0xE2, 0x81, 0x9F)
        | (0xE3, 0x80, 0x80)
        | (0xEF, 0xBB, 0xBF) => 3,
        _ => 0,
    }
}

pub fn completion_tail(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let width = tail_width(bytes, i);
        if width == 0 {
            return false;
        }
        i += width;
    }
    true
}

pub fn line_breaks(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut count = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            count += 1;
        }
        i += 1;
    }
    count
}
