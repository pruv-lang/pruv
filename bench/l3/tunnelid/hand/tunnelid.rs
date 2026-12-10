// LMAP-ACE: Lair dc75b4738 src/remote/identity.ts (header, tailscaleIdentity, cloudflareIdentity, isIP).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpVersion {
    V4,
    V6,
}

struct Bounds {
    start: usize,
    end: usize,
}

fn ascii_space(byte: u8) -> bool {
    byte == 32 || (9 <= byte && byte <= 13)
}

fn trim_bounds(text: &str) -> Bounds {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut start = 0;
    while start < n && ascii_space(bytes[start]) {
        start += 1;
    }
    let mut end = n;
    while start < end && ascii_space(bytes[end - 1]) {
        end -= 1;
    }
    Bounds { start, end }
}

fn ascii_lower(text: &str) -> String {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut out = String::with_capacity(n);
    let mut run = 0;
    let mut i = 0;
    while i < n {
        let byte = bytes[i];
        if 65 <= byte && byte <= 90 {
            out.push_str(&text[run..i]);
            out.push(char::from(byte + 32));
            run = i + 1;
        }
        i += 1;
    }
    out.push_str(&text[run..n]);
    out
}

fn digit(byte: u8) -> bool {
    48 <= byte && byte <= 57
}

fn hex_digit(byte: u8) -> bool {
    digit(byte) || (65 <= byte && byte <= 70) || (97 <= byte && byte <= 102)
}

fn zone_byte(byte: u8) -> bool {
    digit(byte) || (65 <= byte && byte <= 90) || (97 <= byte && byte <= 122)
        || byte == 45 || byte == 46 || byte == 58
}

fn ipv4(bytes: &[u8], start: usize, end: usize) -> bool {
    if end - start < 7 || end - start > 15 { return false; }
    let mut i = start;
    let mut dots = 0;
    let mut digits = 0;
    let mut octet: u8 = 0;
    while i < end {
        let byte = bytes[i];
        if digit(byte) {
            let d = byte - 48;
            if digits == 3 || (digits != 0 && octet == 0)
                || octet > 25 || (octet == 25 && d > 5) {
                return false;
            }
            octet = octet * 10 + d;
            digits += 1;
        } else {
            if byte != 46 || dots == 3 || digits == 0 { return false; }
            dots += 1;
            digits = 0;
            octet = 0;
        }
        i += 1;
    }
    dots == 3 && digits != 0
}

fn ipv6(bytes: &[u8], end: usize) -> bool {
    if end < 2 { return false; }
    let mut i = 0;
    let mut compressed = false;
    if bytes[0] == 58 {
        if bytes[1] != 58 { return false; }
        compressed = true;
        i = 2;
    }
    let mut groups = 0;
    while i < end {
        if groups == 8 { return false; }
        let start = i;
        while i < end && hex_digit(bytes[i]) {
            if i - start == 4 { return false; }
            i += 1;
        }
        if i == start { return false; }
        if i < end && bytes[i] == 46 {
            if !ipv4(bytes, start, end) { return false; }
            return if compressed { groups < 6 } else { groups == 6 };
        }
        groups += 1;
        if i == end { break; }
        if bytes[i] != 58 { return false; }
        i += 1;
        if i < end && bytes[i] == 58 {
            if compressed { return false; }
            compressed = true;
            i += 1;
        } else if i == end {
            return false;
        }
    }
    if compressed { groups < 8 } else { groups == 8 }
}

pub fn ip_version(text: &str) -> Option<IpVersion> {
    let bytes = text.as_bytes();
    let n = bytes.len();
    if ipv4(bytes, 0, n) { return Some(IpVersion::V4); }
    let mut end = 0;
    while end < n && bytes[end] != 37 {
        end += 1;
    }
    if !ipv6(bytes, end) { return None; }
    if end < n {
        let mut i = end + 1;
        if i == n { return None; }
        while i < n {
            if !zone_byte(bytes[i]) { return None; }
            i += 1;
        }
    }
    Some(IpVersion::V6)
}

// The host counts a string header as 1 value, an array by its length and a missing header as 0.
fn one_value(count: usize) -> bool {
    count == 1
}

pub fn ts_login(funnel: bool, count: usize, value: &str) -> Option<String> {
    if funnel || !one_value(count) { return None; }
    let bounds = trim_bounds(value);
    if bounds.start == bounds.end { return None; }
    Some(ascii_lower(&value[bounds.start..bounds.end]))
}

pub fn ts_identity(login: &Option<String>) -> Option<String> {
    match login {
        Some(name) => {
            if name.is_empty() { return None; }
            let mut out = String::with_capacity(10 + name.len());
            out.push_str("tailscale:");
            out.push_str(name);
            Some(out)
        }
        None => None,
    }
}

pub fn cf_source(trust: bool, count: usize, value: &str) -> Option<String> {
    if !trust || !one_value(count) { return None; }
    let bounds = trim_bounds(value);
    let trimmed = &value[bounds.start..bounds.end];
    if ip_version(trimmed) == None { return None; }
    Some(ascii_lower(trimmed))
}
