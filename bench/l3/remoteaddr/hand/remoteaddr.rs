pub fn max_addresses() -> i64 {
    8
}

pub fn address_keep(is_string: bool, origin_ok: bool) -> i64 {
    if is_string && origin_ok { return 1; }
    0
}

pub fn kept_count(kept: i64) -> i64 {
    if kept <= max_addresses() { return kept; }
    max_addresses()
}

fn units(b: u8) -> usize {
    if b >= 240 { return 2; }
    if b < 128 || b >= 192 { return 1; }
    0
}

pub fn log_cut_len(text: &str) -> i64 {
    let bytes = text.as_bytes();
    let n: usize = bytes.len();
    let mut i: usize = 0;
    let mut count: usize = 0;
    while i < n {
        let b: u8 = bytes[i];
        let width: usize = units(b);
        // Continuation bytes still belong to the prefix at the limit.
        if count + width > 200 { return i as i64; }
        count = count + width;
        i = i + 1;
    }
    i as i64
}

pub fn valid_port(is_integer: bool, port: i64, fallback: i64) -> i64 {
    if is_integer && port >= 1024 && port <= 65535 { return port; }
    fallback
}

pub fn app_own_port(is_integer: bool, value: i64) -> i64 {
    if is_integer && value > 0 && value < 65536 { return value; }
    0
}

fn equal_bytes(bytes: &[u8], expected: &str) -> bool {
    let target = expected.as_bytes();
    let n: usize = bytes.len();
    if n != target.len() { return false; }
    let mut i: usize = 0;
    while i < n {
        if bytes[i] != target[i] { return false; }
        i = i + 1;
    }
    true
}

pub fn loopback_host(host: &str) -> i64 {
    let bytes = host.as_bytes();
    if equal_bytes(bytes, "127.0.0.1") || equal_bytes(bytes, "localhost") ||
        equal_bytes(bytes, "[::1]") { return 1; }
    0
}

fn alnum(b: u8) -> bool {
    (b >= 97 && b <= 122) || (b >= 48 && b <= 57)
}

pub fn domain_ok(item: &str) -> i64 {
    let bytes = item.as_bytes();
    let n: usize = bytes.len();
    if n > 253 { return 0; }
    let mut i: usize = 0;
    let mut label: usize = 0;
    let mut prev: u8 = 0;
    let mut dots: usize = 0;
    while i < n {
        let b: u8 = bytes[i];
        if b == 46 {
            if label == 0 || prev == 45 { return 0; }
            label = 0;
            dots = dots + 1;
        } else {
            if !alnum(b) && (b != 45 || label == 0) { return 0; }
            label = label + 1;
            if label > 63 { return 0; }
        }
        prev = b;
        i = i + 1;
    }
    if dots > 0 && label > 0 && prev != 45 { return 1; }
    0
}

pub fn oidc_issuer_code(
    parse_ok: bool, issuer_units: i64, has_search: bool, has_hash: bool, has_username: bool,
    has_password: bool, protocol: i64, packaged: bool, hostname: &str
) -> i64 {
    if !parse_ok || issuer_units > 500 || has_search || has_hash || has_username || has_password {
        return 1;
    }
    if protocol == 1 || (protocol == 2 && !packaged && loopback_host(hostname) == 1) {
        return 0;
    }
    2
}

pub fn issuer_units(text: &str) -> i64 {
    text_units_capped(text, 500)
}

pub fn text_units_capped(text: &str, cap: i64) -> i64 {
    if cap < 0 { return cap + 1; }
    let bytes = text.as_bytes();
    let n: usize = bytes.len();
    // UTF-16 length is bounded by the UTF-8 byte length.
    let mut limit: usize = n;
    if cap < n as i64 { limit = cap as usize; }
    let mut i: usize = 0;
    let mut count: usize = 0;
    while i < n {
        let b: u8 = bytes[i];
        count = count + units(b);
        if count > limit {
            if limit as i64 == i64::MAX { return i64::MAX; }
            return limit as i64 + 1;
        }
        i = i + 1;
    }
    count as i64
}

pub fn oidc_text_code(client_units: i64, label_units: i64, domain_count: i64) -> i64 {
    if client_units < 1 || client_units > 200 { return 1; }
    if label_units < 1 || label_units > 40 { return 2; }
    if domain_count > 20 { return 3; }
    0
}
