fn ascii_lower(byte: u8) -> u8 {
    if b'A' <= byte && byte <= b'Z' {
        return byte + 32;
    }
    byte
}

pub fn archive_ext_code(path: &str) -> i64 {
    let bytes = path.as_bytes();
    let n = bytes.len();
    if n < 7 {
        return 0;
    }
    if bytes[n - 7] == b'.'
        && ascii_lower(bytes[n - 6]) == b't'
        && ascii_lower(bytes[n - 5]) == b'a'
        && ascii_lower(bytes[n - 4]) == b'r'
        && bytes[n - 3] == b'.'
        && ascii_lower(bytes[n - 2]) == b'g'
        && ascii_lower(bytes[n - 1]) == b'z'
    {
        return 1;
    }
    0
}

fn ascii_space(byte: u8) -> bool {
    byte == b' ' || (9 <= byte && byte <= 13)
}

fn skip_space(bytes: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < bytes.len() && ascii_space(bytes[i]) {
        i += 1;
    }
    i
}

fn ascii_digit(byte: u8) -> bool {
    b'0' <= byte && byte <= b'9'
}

fn read_decimal(bytes: &[u8], start: usize) -> (usize, i64) {
    let mut i = start;
    let mut value = 0;
    while i < bytes.len() && ascii_digit(bytes[i]) {
        if value < 10000000000000000 {
            let digit = bytes[i] - b'0';
            value = value * 10 + i64::from(digit);
        } else {
            value = 100000000000000000;
        }
        i += 1;
    }
    (i, value)
}

pub fn range_ok(header: &str, offset: i64, total: i64) -> bool {
    let bytes = header.as_bytes();
    let n = bytes.len();
    let first = skip_space(bytes, 0);
    if n - first < 11
        || bytes[first] != b'b'
        || bytes[first + 1] != b'y'
        || bytes[first + 2] != b't'
        || bytes[first + 3] != b'e'
        || bytes[first + 4] != b's'
        || bytes[first + 5] != b' '
    {
        return false;
    }
    let start_field = read_decimal(bytes, first + 6);
    let dash = start_field.0;
    if dash == first + 6 || dash == n || bytes[dash] != b'-' || start_field.1 != offset {
        return false;
    }
    let end_field = read_decimal(bytes, dash + 1);
    let slash = end_field.0;
    if slash == dash + 1 || slash == n || bytes[slash] != b'/' {
        return false;
    }
    let total_field = read_decimal(bytes, slash + 1);
    let end = total_field.0;
    end > slash + 1 && total_field.1 == total && skip_space(bytes, end) == n
}

pub fn part_action(name: &str, sha: &str) -> i64 {
    let bytes = name.as_bytes();
    let hash = sha.as_bytes();
    let n = bytes.len();
    if n < 5
        || bytes[n - 5] != b'.'
        || bytes[n - 4] != b'p'
        || bytes[n - 3] != b'a'
        || bytes[n - 2] != b'r'
        || bytes[n - 1] != b't'
    {
        return 0;
    }
    if n - 5 != hash.len() {
        return 1;
    }
    let mut i = 0;
    while i < hash.len() {
        if bytes[i] != hash[i] {
            return 1;
        }
        i += 1;
    }
    0
}

pub fn part_reset(part_size: i64, asset_size: i64) -> bool {
    part_size > asset_size
}

pub fn space_verdict(free: i64, size: i64, offset: i64) -> i64 {
    if free >= (size - offset) * 3 {
        return 0;
    }
    (size * 3 + 1048575) / 1048576
}

pub fn linux_job(platform: &str) -> bool {
    let bytes = platform.as_bytes();
    bytes.len() >= 6
        && bytes[0] == b'l'
        && bytes[1] == b'i'
        && bytes[2] == b'n'
        && bytes[3] == b'u'
        && bytes[4] == b'x'
        && bytes[5] == b'-'
}
