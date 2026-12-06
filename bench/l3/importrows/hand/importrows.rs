pub fn num_of(kind: i64, v: i64) -> i64 {
    if kind == 0 || kind == 1 { return v; }
    return 0;
}

pub fn same_site_code(raw: i64) -> i64 {
    if raw >= 0 && raw <= 2 { return raw; }
    return 3;
}

pub fn firefox_same_site(has_raw: bool, same_site: i64, raw: i64) -> i64 {
    if has_raw && same_site == 1 && raw == 0 { return 3; }
    return same_site_code(same_site);
}

pub fn chromium_has_domain(host_key: &str) -> bool {
    let bytes = host_key.as_bytes();
    return bytes.len() > 0 && bytes[0] == 46;
}

pub fn chromium_cookie_url(host_key: &str, path: &str, secure: bool, source_scheme: i64) -> String {
    let bytes = host_key.as_bytes();
    let n: usize = bytes.len();
    let mut i: usize = 0;
    while i < n && bytes[i] == 46 { i = i + 1; }
    let mut url: String = String::new();
    if secure || source_scheme == 2 { url.push_str("https://"); }
    else { url.push_str("http://"); }
    url.push_str(&host_key[i..]);
    let path_bytes = path.as_bytes();
    if path_bytes.len() == 0 || path_bytes[0] != 47 { url.push_str("/"); }
    url.push_str(path);
    return url;
}

pub fn epoch_gap() -> i64 { return 11644473600; }

fn floor_div(value: i64, unit: i64) -> i64 {
    if value < 0 { return -1 - (-(value + 1)) / unit; }
    return value / unit;
}

pub fn chromium_expiry(expires_us: i64) -> i64 {
    if expires_us == 0 { return 0; }
    return floor_div(expires_us, 1000000) - epoch_gap();
}

fn ascii_space(b: u8) -> bool { return b == 32 || (b >= 9 && b <= 13); }

pub fn cookie_version(is_text: bool, text: &str, number: i64) -> i64 {
    if !is_text { return number; }
    let bytes = text.as_bytes();
    let n: usize = bytes.len();
    let mut i: usize = 0;
    while i < n && ascii_space(bytes[i]) { i = i + 1; }
    let mut negative: bool = false;
    if i < n && (bytes[i] == 45 || bytes[i] == 43) {
        negative = bytes[i] == 45;
        i = i + 1;
    }
    // A negative accumulator can represent the full signed range.
    let mut value: i64 = 0;
    let mut last: i64 = 7;
    if negative { last = 8; }
    while i < n {
        let b: u8 = bytes[i];
        if b < 48 || b > 57 { break; }
        let digit: i64 = i64::from(b - 48);
        if value < -922337203685477580 || (value == -922337203685477580 && digit > last) {
            return 0;
        }
        value = value * 10 - digit;
        i = i + 1;
    }
    if negative { return value; }
    return -value;
}

pub fn firefox_expiry(expiry: i64, version: i64) -> i64 {
    if version >= 16 { return floor_div(expiry, 1000); }
    return expiry;
}

fn attr_name(i: usize) -> &'static str {
    if i == 0 { return "userContextId"; }
    if i == 1 { return "partitionKey"; }
    if i == 2 { return "firstPartyDomain"; }
    if i == 3 { return "privateBrowsingId"; }
    return "geckoViewUserContextId";
}

fn hex(b: u8) -> u8 {
    if b >= 48 && b <= 57 { return b - 48; }
    if b >= 65 && b <= 70 { return b - 65 + 10; }
    if b >= 97 && b <= 102 { return b - 97 + 10; }
    return 16;
}

fn key_eq(origin: &str, start: usize, end: usize, name: &str) -> bool {
    let bytes = origin.as_bytes();
    let target = name.as_bytes();
    let n: usize = target.len();
    let mut i: usize = start;
    let mut j: usize = 0;
    while i < end && j < n {
        let mut b: u8 = bytes[i];
        i = i + 1;
        if b == 43 {
            b = 32;
        } else if b == 37 && end - i >= 2 {
            let hi: u8 = hex(bytes[i]);
            let lo: u8 = hex(bytes[i + 1]);
            if hi < 16 && lo < 16 {
                b = hi * 16 + lo;
                i = i + 2;
            }
        }
        if b != target[j] { return false; }
        j = j + 1;
    }
    return i == end && j == n;
}

fn attr_mask(origin: &str) -> i64 {
    let bytes = origin.as_bytes();
    let n: usize = bytes.len();
    if n == 0 || bytes[0] != 94 { return 0; }
    let mut i: usize = 1;
    // URLSearchParams removes an initial question mark from its string input.
    if i < n && bytes[i] == 63 { i = i + 1; }
    let mut mask: i64 = 0;
    while i < n {
        let start: usize = i;
        while i < n && bytes[i] != 61 && bytes[i] != 38 { i = i + 1; }
        let end: usize = i;
        if start < end {
            let mut k: usize = 0;
            let mut bit: i64 = 1;
            while k < 5 {
                if key_eq(origin, start, end, attr_name(k)) { mask = mask | bit; }
                k = k + 1;
                bit = bit * 2;
            }
        }
        while i < n && bytes[i] != 38 { i = i + 1; }
        if i < n { i = i + 1; }
    }
    return mask;
}

pub fn firefox_row_code(expiry: i64, version: i64, now_ms: i64, origin: &str, partitioned_flag: i64) -> i64 {
    if firefox_expiry(expiry, version) <= floor_div(now_ms, 1000) { return 1; }
    let mask: i64 = attr_mask(origin);
    if (mask & 1) != 0 { return 2; }
    if (mask & 2) != 0 || partitioned_flag == 1 { return 3; }
    if (mask & 28) != 0 { return 2; }
    return 0;
}

pub fn firefox_has_domain(host: &str) -> bool { return chromium_has_domain(host); }

pub fn firefox_path_default(is_text: bool, path: &str) -> bool {
    return !is_text || path.len() == 0;
}

pub fn firefox_url(host: &str, secure: bool, scheme_map: i64) -> String {
    let mut start: usize = 0;
    if firefox_has_domain(host) { start = 1; }
    let mut url: String = String::new();
    if secure || ((scheme_map & 2) != 0 && (scheme_map & 1) == 0) { url.push_str("https://"); }
    else { url.push_str("http://"); }
    url.push_str(&host[start..]);
    url.push_str("/");
    return url;
}
