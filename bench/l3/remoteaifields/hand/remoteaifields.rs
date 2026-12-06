pub fn name_chars() -> i64 { 80 }
pub fn os_chars() -> i64 { 80 }
pub fn version_chars() -> i64 { 40 }
pub fn detail_chars() -> i64 { 160 }
pub fn check_rows() -> i64 { 8 }
pub fn device_id_max() -> i64 { 200 }

pub fn listen_state(door_on: bool, ts_enabled: bool, ts_listening_null: bool, cf_enabled: bool, cf_listening_null: bool) -> i64 {
    if !door_on { return 0; }
    let mut failed = 0;
    if ts_enabled && !ts_listening_null { failed += 1; }
    if cf_enabled && !cf_listening_null { failed += 2; }
    if failed == 0 { return 1; }
    2 + failed
}

fn count_flags(flags: &[i64], wanted: i64) -> usize {
    let mut count = 0;
    let mut i = 0;
    while i < flags.len() {
        if flags[i] == wanted { count += 1; }
        i += 1;
    }
    count
}

pub fn live_devices(revoked: &[i64]) -> i64 { count_flags(revoked, 0) as i64 }
pub fn open_invites(open: &[i64]) -> i64 { count_flags(open, 1) as i64 }

fn utf16_units(bytes: &[u8], mut i: usize, end: usize, limit: usize) -> usize {
    let mut units = 0;
    while i < end && units <= limit {
        let b = bytes[i];
        if b >= 240 { units += 2; }
        else if b < 128 || b >= 192 { units += 1; }
        i += 1;
    }
    units
}

// Decode just the UTF-8 sequences recognized by JS trim.
fn space_width(bytes: &[u8], i: usize, end: usize) -> usize {
    let a = bytes[i];
    if a == 32 || (a >= 9 && a <= 13) { return 1; }
    if end - i >= 2 && a == 194 && bytes[i + 1] == 160 { return 2; }
    if end - i < 3 { return 0; }
    let b = bytes[i + 1];
    let c = bytes[i + 2];
    if (a == 225 && b == 154 && c == 128)
        || (a == 226 && b == 128 && ((c >= 128 && c <= 138) || c == 168 || c == 169 || c == 175))
        || (a == 226 && b == 129 && c == 159)
        || (a == 227 && b == 128 && c == 128)
        || (a == 239 && b == 187 && c == 191)
    { return 3; }
    0
}

fn trim_bounds(bytes: &[u8]) -> (usize, usize) {
    let mut left = 0;
    let mut right = bytes.len();
    while left < right {
        let width = space_width(bytes, left, right);
        if width == 0 { break; }
        left += width;
    }
    while left < right {
        let mut start = right - 1;
        while start > left && bytes[start] >= 128 && bytes[start] < 192 {
            start -= 1;
        }
        if space_width(bytes, start, right) == 0 { break; }
        right = start;
    }
    (left, right)
}

pub fn device_id_code(is_text: bool, value: &str) -> i64 {
    if !is_text || value.is_empty() { return 1; }
    if utf16_units(value.as_bytes(), 0, value.len(), device_id_max() as usize) > device_id_max() as usize {
        return 1;
    }
    0
}

pub fn name_code(is_text: bool, value: &str) -> i64 {
    if !is_text { return 1; }
    let bytes = value.as_bytes();
    let (left, right) = trim_bounds(bytes);
    if left == right || utf16_units(bytes, left, right, name_chars() as usize) > name_chars() as usize {
        return 1;
    }
    0
}

pub fn name_trimmed(value: &str) -> String {
    let (left, right) = trim_bounds(value.as_bytes());
    value[left..right].to_owned()
}

pub fn needs_human(phase: &str, approval_opened: bool, not_owned_off: bool) -> i64 {
    if not_owned_off || approval_opened { return 1; }
    if phase == "needs-approval" || phase == "needs-login" || phase == "needs-machine-auth"
        || phase == "stopped" || phase == "missing" || phase == "denied" || phase == "conflict"
    { return 1; }
    0
}

pub fn device_live_code(found: bool, revoked: bool) -> i64 {
    if !found || revoked { return 1; }
    0
}

pub fn settle_code(run_failed: bool, before: bool, reflected_after: bool) -> i64 {
    if !run_failed { return 0; }
    if before || !reflected_after { return 1; }
    2
}
