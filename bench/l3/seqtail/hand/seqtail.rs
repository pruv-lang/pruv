fn tail_max() -> usize { 65_536 }

fn c1_kind(byte: u8) -> u8 {
    if byte == 155 { return b'['; }
    if byte == 157 { return b']'; }
    if byte == 144 { return b'P'; }
    if byte == 159 { return b'_'; }
    if byte == 158 { return b'^'; }
    if byte == 152 { return b'X'; }
    0
}

pub fn last_introducer(data: &str) -> i64 {
    let bytes = data.as_bytes();
    let mut i = bytes.len();
    while i > 0 {
        i -= 1;
        if bytes[i] == 27 ||
            (bytes[i] == 194 && i + 1 < bytes.len() && c1_kind(bytes[i + 1]) != 0)
        {
            return i as i64;
        }
    }
    -1
}

fn bmp_width(first: u8) -> usize {
    if first < 128 { return 1; }
    if first < 224 { return 2; }
    3
}

pub fn sequence_done(text: &str) -> bool {
    let bytes = text.as_bytes();
    let n = bytes.len();
    if n == 0 { return false; }
    let first = bytes[0];
    let mut kind = 0;
    let mut body = 2;
    if first == 194 && n >= 2 { kind = c1_kind(bytes[1]); }
    if kind == 0 {
        if first >= 240 { return true; }
        let width = bmp_width(first);
        if n <= width { return false; }
        kind = bytes[width];
        if kind >= 128 { return true; }
        body = width + 1;
    }

    if kind == 91 {
        let mut i = body;
        while i < n {
            let byte = bytes[i];
            if byte >= 64 && byte <= 126 { return true; }
            i += 1;
        }
        return false;
    }
    if kind == 93 || kind == 80 || kind == 95 || kind == 94 || kind == 88 {
        let mut i = body;
        while i < n {
            let byte = bytes[i];
            if (kind == 93 && byte == 7) || (byte == 194 && i + 1 < n && bytes[i + 1] == 156) {
                return true;
            }
            i += 1;
        }
        return false;
    }
    // ESC intermediate kinds: ()*+-./#% and space.
    if kind == 40 || kind == 41 || kind == 42 || kind == 43 || kind == 45 ||
        kind == 46 || kind == 47 || kind == 35 || kind == 37 || kind == 32
    {
        return n > body;
    }
    true
}

fn over_limit(text: &str) -> bool {
    let bytes = text.as_bytes();
    let limit = tail_max();
    if bytes.len() <= limit { return false; }
    let mut units: usize = 0;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte < 128 || byte >= 192 {
            units += 1;
            if byte >= 240 { units += 1; }
            if units > limit { return true; }
        }
        i += 1;
    }
    false
}

pub fn next_tail(previous: &str, data: &str) -> String {
    let at = last_introducer(data);
    if at >= 0 {
        let rest = &data[at as usize..];
        if sequence_done(rest) || over_limit(rest) { return String::new(); }
        return rest.to_owned();
    }
    if !previous.is_empty() {
        let mut rest = String::with_capacity(previous.len() + data.len());
        rest.push_str(previous);
        rest.push_str(data);
        if sequence_done(&rest) || over_limit(&rest) { return String::new(); }
        return rest;
    }
    String::new()
}
