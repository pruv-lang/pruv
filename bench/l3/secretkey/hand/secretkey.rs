// LMAP-BX hand Rust: Lair 653ace14 src/logic/mcp-secret-key.ts (MCP_SECRET_KEY, MCP_OAUTH_KEY, the two byte caps,
// MCP_SECRET_BAD_CHAR, validMcpSecretKey, screenMcpSecretKey) and src/backend/inputs/accounts.ts (PROVIDER_KEY_MAX,
// validMcpSecretValue, cleanProviderKeyValue). Text is UTF-8 walked as bytes; every regex class is ASCII except the
// name length (UTF-16 units, no `u` flag) and the C1 / U+2028 / U+2029 test of the provider key (2- and 3-byte forms).
// `trim()` is ASCII 9..13 and 32 (KD-1). The host keeps the `typeof` tests.

// MCP_SECRET_MAX_BYTES (l7)
pub fn mcp_secret_max_bytes() -> i64 {
    8192
}

// MCP_OAUTH_SECRET_MAX_BYTES (l8)
pub fn mcp_oauth_secret_max_bytes() -> i64 {
    16384
}

// PROVIDER_KEY_MAX (accounts.ts l13)
pub fn provider_key_max() -> i64 {
    4096
}

// [A-Za-z0-9_-]
fn is_id_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

// [\u0000-\u001f\u007f/\\]: a byte the name may not hold
fn is_name_bad(b: u8) -> bool {
    b < 32 || b == 127 || b == b'/' || b == b'\\'
}

// UTF-16 units a UTF-8 byte starts: 2 for a 4-byte lead, 0 for a continuation byte, else 1
fn units(b: u8) -> i64 {
    if b >= 240 {
        2
    } else if b < 128 || b >= 192 {
        1
    } else {
        0
    }
}

// the run of id bytes at the start, read up to 65 bytes (one more than the id may hold)
fn id_end(t: &[u8]) -> usize {
    let mut i = 0;
    while i < t.len() && i <= 64 && is_id_byte(t[i]) {
        i += 1;
    }
    i
}

// [^\u0000-\u001f\u007f/\\]{1,64}$ from lo: 1..64 UTF-16 units, no bad byte
fn valid_name(t: &[u8], lo: usize) -> bool {
    let mut u: i64 = 0;
    let mut i = lo;
    while i < t.len() {
        let b = t[i];
        if is_name_bad(b) {
            return false;
        }
        u += units(b);
        if u > 64 {
            return false;
        }
        i += 1;
    }
    u >= 1
}

// (?:token|client|client-secret)$ from lo
fn is_oauth_kind(t: &[u8], lo: usize) -> bool {
    let r = &t[lo..];
    r == b"token" || r == b"client" || r == b"client-secret"
}

// MCP_SECRET_KEY.test (l5)
pub fn valid_mcp_secret_key(key: &str) -> bool {
    let t = key.as_bytes();
    let n = t.len();
    if t == b"issue/linear/key" || t == b"issue/jira/token" {
        return true;
    }
    let e = id_end(t);
    if e == 0 || e > 64 || e >= n || t[e] != b'/' {
        return false;
    }
    let r = e + 1;
    if t[r..].starts_with(b"env/") {
        return valid_name(t, r + 4);
    }
    if t[r..].starts_with(b"header/") {
        return valid_name(t, r + 7);
    }
    if t[r..].starts_with(b"oauth/") {
        return is_oauth_kind(t, r + 6);
    }
    false
}

// MCP_OAUTH_KEY.test (l6)
pub fn is_oauth_key(key: &str) -> bool {
    let t = key.as_bytes();
    t.ends_with(b"/oauth/token") || t.ends_with(b"/oauth/client") || t.ends_with(b"/oauth/client-secret")
}

// MCP_SECRET_BAD_CHAR.test (l11)
pub fn has_bad_secret_char(v: &str) -> bool {
    let t = v.as_bytes();
    let mut i = 0;
    while i < t.len() {
        let b = t[i];
        if b == 0 || b == b'\r' || b == b'\n' {
            return true;
        }
        i += 1;
    }
    false
}

// screenMcpSecretKey (l16-18)
pub fn screen_mcp_secret_key(key: &str) -> bool {
    valid_mcp_secret_key(key) && (!is_oauth_key(key) || key.as_bytes().ends_with(b"/oauth/client-secret"))
}

// validMcpSecretValue (accounts.ts l15-16) after the host's `typeof`
pub fn valid_mcp_secret_value(key: &str, value: &str) -> bool {
    let cap = if is_oauth_key(key) { mcp_oauth_secret_max_bytes() } else { mcp_secret_max_bytes() };
    value.len() as i64 <= cap && !has_bad_secret_char(value)
}

// the ASCII part of trim() (KD-1)
fn is_trim_byte(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// cleanProviderKeyValue (accounts.ts l18-24) after the host's `typeof`: Some(clean key), or None for undefined
pub fn clean_provider_key(value: &str) -> Option<String> {
    let t = value.as_bytes();
    let n = t.len();
    if n == 0 {
        return Some(String::new());
    }
    let mut lo = 0;
    while lo < n && is_trim_byte(t[lo]) {
        lo += 1;
    }
    let mut hi = n;
    while hi > lo && is_trim_byte(t[hi - 1]) {
        hi -= 1;
    }
    if lo == hi {
        return None;
    }
    // [\u0000-\u001f\u007f-\u009f  ] and the UTF-16 length in one walk
    let mut u: i64 = 0;
    let mut i = lo;
    while i < hi {
        let b = t[i];
        if b < 32 || b == 127 {
            return None;
        }
        if b == 0xC2 && i + 1 < hi && t[i + 1] >= 0x80 && t[i + 1] <= 0x9F {
            return None;
        }
        if b == 0xE2 && i + 2 < hi && t[i + 1] == 0x80 && (t[i + 2] == 0xA8 || t[i + 2] == 0xA9) {
            return None;
        }
        u += units(b);
        i += 1;
    }
    if u > provider_key_max() {
        return None;
    }
    Some(value[lo..hi].to_string())
}
