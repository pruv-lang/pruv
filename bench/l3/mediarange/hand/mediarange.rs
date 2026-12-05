pub struct Range {
    pub ok: bool,
    pub start: i64,
    pub end: i64,
    pub partial: bool,
}

fn space(byte: u8) -> bool {
    return (9 <= byte && byte <= 13) || byte == 32;
}

fn digit(byte: u8) -> bool {
    return 48 <= byte && byte <= 57;
}

fn append_digit(value: u64, byte: u8) -> u64 {
    let next = value * 10 + u64::from(byte - 48);
    return if next > 9007199254740992 { 9007199254740992 } else { next };
}

pub fn byte_range(header: &str, has_header: bool, size: i64) -> Range {
    let full = Range { ok: true, start: 0, end: size - 1, partial: false };
    if !has_header || header.is_empty() { return full; }
    let bytes = header.as_bytes();
    let mut lo: usize = 0;
    let mut hi = bytes.len();
    while lo < hi && space(bytes[lo]) {
        lo = lo + 1;
    }
    while lo < hi && space(bytes[hi - 1]) {
        hi = hi - 1;
    }
    if hi - lo < 7 || bytes[lo] != 98 || bytes[lo + 1] != 121 ||
        bytes[lo + 2] != 116 || bytes[lo + 3] != 101 || bytes[lo + 4] != 115 ||
        bytes[lo + 5] != 61 { return full; }

    let left = lo + 6;
    let mut at = left;
    let mut first: u64 = 0;
    while at < hi && digit(bytes[at]) {
        first = append_digit(first, bytes[at]);
        at = at + 1;
    }
    if at == hi || bytes[at] != 45 { return full; }
    let suffix = at == left;
    at = at + 1;
    let right = at;
    let mut last: u64 = 0;
    while at < hi && digit(bytes[at]) {
        last = append_digit(last, bytes[at]);
        at = at + 1;
    }
    if at != hi || (suffix && at == right) { return full; }

    let mut start = first as i64;
    let mut end = size - 1;
    if suffix {
        start = if last as i64 > size { 0 } else { size - last as i64 };
    } else if at != right && (last as i64) < end {
        end = last as i64;
    }
    if start >= size || start > end {
        return Range { ok: false, start: 0, end: 0, partial: false };
    }
    return Range { ok: true, start, end, partial: true };
}

fn matches4(bytes: &[u8], at: usize, a: u8, b: u8, c: u8, d: u8) -> bool {
    return at <= bytes.len() && bytes.len() - at >= 4 &&
        bytes[at] == a && bytes[at + 1] == b && bytes[at + 2] == c && bytes[at + 3] == d;
}

fn has_webm(bytes: &[u8]) -> bool {
    if bytes.len() < 4 { return false; }
    let mut at: usize = 0;
    while at <= bytes.len() - 4 {
        if matches4(bytes, at, 119, 101, 98, 109) { return true; }
        at = at + 1;
    }
    return false;
}

pub fn container_type(bytes: &[u8], media: i64) -> i64 {
    if media == 2 { return 1; }
    let ftyp = matches4(bytes, 4, 102, 116, 121, 112);
    if media == 1 {
        if bytes.len() >= 3 && bytes[0] == 73 && bytes[1] == 68 && bytes[2] == 51 {
            return 2;
        }
        if bytes.len() >= 2 && bytes[0] == 255 {
            let sync = bytes[1];
            if (sync & 224) == 224 && (sync & 6) != 0 { return 2; }
            if (sync & 246) == 240 { return 3; }
        }
        if matches4(bytes, 0, 82, 73, 70, 70) { return 4; }
        if matches4(bytes, 0, 102, 76, 97, 67) { return 5; }
        if matches4(bytes, 0, 79, 103, 103, 83) { return 6; }
        if ftyp { return 7; }
        if matches4(bytes, 0, 26, 69, 223, 163) { return 8; }
        return 0;
    }
    if ftyp { return if matches4(bytes, 8, 113, 116, 32, 32) { 9 } else { 10 }; }
    if matches4(bytes, 4, 109, 111, 111, 118) ||
        matches4(bytes, 4, 109, 100, 97, 116) ||
        matches4(bytes, 4, 119, 105, 100, 101) ||
        matches4(bytes, 4, 102, 114, 101, 101) ||
        matches4(bytes, 4, 115, 107, 105, 112) ||
        matches4(bytes, 4, 112, 110, 111, 116) { return 9; }
    if matches4(bytes, 0, 26, 69, 223, 163) {
        return if has_webm(bytes) { 11 } else { 12 };
    }
    if matches4(bytes, 0, 82, 73, 70, 70) && matches4(bytes, 8, 65, 86, 73, 32) { return 13; }
    return 0;
}
