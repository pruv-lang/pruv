fn find(text: &str, mut at: usize, end: usize, byte: u8) -> usize {
    while at < end {
        if text.as_bytes()[at] == byte { return at; }
        at += 1;
    }
    at
}

fn space(byte: u8) -> bool {
    byte == 32 || (9 <= byte && byte <= 13)
}

fn trim(text: &str, mut lo: usize, mut hi: usize) -> (usize, usize) {
    while lo < hi && space(text.as_bytes()[lo]) { lo += 1; }
    while lo < hi && space(text.as_bytes()[hi - 1]) { hi -= 1; }
    (lo, hi)
}

fn fold(byte: u8) -> u8 {
    if 65 <= byte && byte <= 90 { return byte + 32; }
    byte
}

fn equal(a: &str, start: usize, end: usize, b: &str, other: usize, limit: usize, insensitive: bool) -> bool {
    if end - start != limit - other { return false; }
    let mut i = 0;
    while i < end - start {
        let x = a.as_bytes()[start + i];
        let y = b.as_bytes()[other + i];
        if insensitive {
            if fold(x) != fold(y) { return false; }
        } else if x != y { return false; }
        i += 1;
    }
    true
}

fn advance(end: usize, limit: usize) -> usize {
    if end < limit { return end + 1; }
    end
}

fn scan_ladder(raw: &str, names: &str, malformed: bool) -> i64 {
    let mut seen = vec![];
    let mut start = 0;
    while start < names.len() && seen.len() < 1000 {
        seen.push(false);
        start = advance(find(names, start, names.len(), 10), names.len());
    }
    let (mut duplicate, mut invalid) = (0, 0);
    let mut at = 0;
    while at < raw.len() {
        let end = find(raw, at, raw.len(), 10);
        let value = advance(end, raw.len());
        let stop = find(raw, value, raw.len(), 10);
        start = 0;
        let mut index = 0;
        while start < names.len() && index < seen.len() {
            let next = find(names, start, names.len(), 10);
            if equal(raw, at, end, names, start, next, true) {
                let code = index as i64 + 1;
                if seen[index] && (duplicate == 0 || code < duplicate) {
                    duplicate = code;
                }
                if malformed && !seen[index] && (invalid == 0 || code < invalid) {
                    let (lo, hi) = trim(raw, value, stop);
                    if lo == hi || find(raw, lo, hi, 44) < hi { invalid = code; }
                }
                seen[index] = true;
            }
            start = advance(next, names.len());
            index += 1;
        }
        at = advance(stop, raw.len());
    }
    if duplicate != 0 { return duplicate; }
    if invalid != 0 { return 1000 + invalid; }
    0
}

pub fn header_dup(raw: &str, names: &str) -> i64 {
    scan_ladder(raw, names, false)
}

pub fn header_verdict(raw: &str, names: &str) -> i64 {
    scan_ladder(raw, names, true)
}

fn single(raw: &str, name: &str) -> (i64, usize, usize) {
    let mut at = 0;
    let mut code = 1;
    let (mut lo, mut hi) = (0, 0);
    while at < raw.len() {
        let end = find(raw, at, raw.len(), 10);
        let value = advance(end, raw.len());
        let stop = find(raw, value, raw.len(), 10);
        if equal(raw, at, end, name, 0, name.len(), true) {
            if code == 0 { return (2, 0, 0); }
            code = 0;
            lo = value;
            hi = stop;
        }
        at = advance(stop, raw.len());
    }
    (code, lo, hi)
}

pub fn header_one(raw: &str, name: &str) -> (i64, i64, i64) {
    let (code, start, end) = single(raw, name);
    if code != 0 { return (code, 0, 0); }
    let (lo, hi) = trim(raw, start, end);
    if lo == hi { return (3, 0, 0); }
    if find(raw, lo, hi, 44) < hi { return (4, 0, 0); }
    (0, lo as i64, (hi - lo) as i64)
}

pub fn ws_protocols(raw: &str) -> Vec<i64> {
    let (code, mut at, end) = single(raw, "sec-websocket-protocol");
    if code == 2 { return vec![1]; }
    let mut out = vec![0];
    while at < end {
        let stop = find(raw, at, end, 44);
        let (lo, hi) = trim(raw, at, stop);
        if lo < hi {
            out.push(lo as i64);
            out.push((hi - lo) as i64);
        }
        at = advance(stop, end);
    }
    out
}

fn hex_digit(byte: u8) -> i64 {
    let lower = fold(byte);
    if 48 <= lower && lower <= 57 { return i64::from(lower - 48); }
    if 97 <= lower && lower <= 102 { return i64::from(lower - 87); }
    -1
}

fn escape(text: &str, at: usize, end: usize) -> i64 {
    if end - at < 3 { return -1; }
    let hi = hex_digit(text.as_bytes()[at + 1]);
    let lo = hex_digit(text.as_bytes()[at + 2]);
    if hi < 0 || lo < 0 { return -1; }
    hi * 16 + lo
}

fn valid_percent(text: &str, start: usize, end: usize) -> bool {
    let mut i = start;
    while i < end {
        if text.as_bytes()[i] == 37 {
            if escape(text, i, end) < 0 { return false; }
            i += 3;
        } else { i += 1; }
    }
    true
}

fn row(code: i64) -> Vec<i64> {
    vec![code]
}

pub fn pct_decode(text: &str) -> Vec<i64> {
    let mut out = row(0);
    let mut i = 0;
    while i < text.len() {
        if text.as_bytes()[i] == 37 {
            let byte = escape(text, i, text.len());
            if byte < 0 { return row(1); }
            out.push(byte);
            i += 3;
        } else {
            out.push(i64::from(text.as_bytes()[i]));
            i += 1;
        }
    }
    out
}

pub fn parse_cookies(cookie: &str) -> Vec<i64> {
    let mut out = row(0);
    if cookie.is_empty() { return out; }
    let mut at = 0;
    while at <= cookie.len() {
        let end = find(cookie, at, cookie.len(), 59);
        let eq = find(cookie, at, end, 61);
        if eq == at || eq == end { return row(1); }
        let (key, key_end) = trim(cookie, at, eq);
        if key == key_end { return row(1); }
        let mut prev = 1;
        while prev + 1 < out.len() {
            let pos = out[prev] as usize;
            let size = out[prev + 1] as usize;
            if pos <= cookie.len() && size <= cookie.len() - pos
                && equal(cookie, key, key_end, cookie, pos, pos + size, false) {
                return row(1);
            }
            prev += 4;
        }
        let (value, value_end) = trim(cookie, eq + 1, end);
        if !valid_percent(cookie, value, value_end) { return row(1); }
        out.push(key as i64);
        out.push((key_end - key) as i64);
        out.push(value as i64);
        out.push((value_end - value) as i64);
        if end == cookie.len() { return out; }
        at = end + 1;
    }
    row(1)
}

pub fn cookie_policy(ssh: bool, development: bool, packaged: bool) -> i64 {
    if ssh { return 2; }
    if !packaged && development { return 1; }
    0
}

fn uri_safe(byte: u8) -> bool {
    (65 <= byte && byte <= 90) || (97 <= byte && byte <= 122)
        || (48 <= byte && byte <= 57) || byte == 45 || byte == 95
        || byte == 46 || byte == 33 || byte == 126 || byte == 42
        || byte == 39 || byte == 40 || byte == 41
}

fn hex_upper(nibble: u8) -> u8 {
    if nibble < 10 { return nibble + 48; }
    nibble + 55
}

pub fn set_cookie_text(name: &str, value: &str, max_age_flag: bool, max_age: i64, clear: bool, secure: bool) -> String {
    let mut out = String::from(name);
    out.push('=');
    if !clear {
        let mut i = 0;
        while i < value.len() {
            let byte = value.as_bytes()[i];
            if uri_safe(byte) {
                out.push(char::from(byte));
            } else {
                out.push('%');
                out.push(char::from(hex_upper(byte / 16)));
                out.push(char::from(hex_upper(byte % 16)));
            }
            i += 1;
        }
    }
    out.push_str("; Path=/; HttpOnly");
    if secure { out.push_str("; Secure"); }
    out.push_str("; SameSite=Lax");
    if clear {
        out.push_str("; Max-Age=0");
    } else if max_age_flag {
        out.push_str("; Max-Age=");
        let mut age = max_age;
        if age < 0 { age = 0; }
        use std::fmt::Write;
        write!(out, "{age}").unwrap();
    }
    out
}

pub fn expiry_ms(mode_code: i64) -> i64 {
    if mode_code == 1 { return 12 * 3_600_000; }
    30 * 24 * 3_600_000
}

pub fn web_expired(has_credential: bool, expires_ms: i64, now_ms: i64) -> bool {
    !has_credential || expires_ms <= now_ms
}
