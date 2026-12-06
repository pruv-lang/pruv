// Lair 417befa1, src/backend/automation/event-ingest.ts (pure judgements only). Hand Rust shaped as the Pruv port.
// Bytes are u8, positions usize. The host keeps the tables, the hour cut-off time, sha256, timingSafeEqual and every IO.

pub fn title_max() -> i64 { 300 }
pub fn excerpt_max() -> i64 { 8_000 }

/// Line 96: `cause ? (cause.depth ?? 0) + 1 : 0`.
pub fn next_depth(has_cause: bool, depth_known: bool, cause_depth: i64) -> i64 {
    assert!(cause_depth >= 0 && cause_depth <= 1_000_000_000);
    if !has_cause { return 0; }
    if depth_known { cause_depth + 1 } else { 1 }
}

/// Line 97: `cause ? cause.rootId ?? cause.id : id`: 0 own id, 1 cause.rootId, 2 cause.id.
pub fn root_pick(has_cause: bool, has_root_id: bool) -> i64 {
    if !has_cause { return 0; }
    if has_root_id { 1 } else { 2 }
}

/// Lines 102-104: 0 none, 1 depth, 2 root, 3 hour. Order matters.
pub fn chain_limit(has_cause: bool, depth: i64, max_depth: i64, root_count: i64, max_per_root: i64, hour_count: i64, max_per_hour: i64) -> i64 {
    assert!(depth >= 0 && depth <= 1_000_000_000 && max_depth >= 0 && max_depth <= 1_000_000_000);
    assert!(root_count >= 0 && root_count <= 1_000_000_000 && max_per_root >= 0 && max_per_root <= 1_000_000_000);
    assert!(hour_count >= 0 && hour_count <= 1_000_000_000 && max_per_hour >= 0 && max_per_hour <= 1_000_000_000);
    if depth > max_depth { return 1; }
    if has_cause && root_count + 1 > max_per_root { return 2; }
    if hour_count + 1 > max_per_hour { return 3; }
    0
}

/// Line 84: the limit value shown for a stop code 1 depth, 2 root, 3 hour.
pub fn limit_value(limit: i64, max_depth: i64, max_per_root: i64, max_per_hour: i64) -> i64 {
    assert!(limit >= 1 && limit <= 3);
    if limit == 1 { max_depth } else if limit == 2 { max_per_root } else { max_per_hour }
}

/// UTF-16 units one byte adds: ASCII and lead bytes of 2/3-byte sequences 1, lead of a 4-byte sequence 2, continuation 0.
fn unit_width(b: u8) -> i64 {
    if b < 0x80 { 1 } else if b < 0xC0 { 0 } else if b < 0xF0 { 1 } else { 2 }
}

/// `text.slice(0, max_units)` (lines 121, 204 style): the UTF-8 byte offset where the cut falls.
/// A cut that would fall inside a surrogate pair stops before the code point (the TS result keeps a lone surrogate).
pub fn cut_units(text: &str, max_units: i64) -> i64 {
    let s = text.as_bytes();
    let n = s.len();
    assert!(max_units >= 0 && max_units <= 1_000_000_000 && n <= 100_000_000);
    let mut i: usize = 0;
    let mut units: i64 = 0;
    while i < n {
        let w = unit_width(s[i]);
        if units + w > max_units { return i as i64; }
        units += w;
        i += 1;
    }
    n as i64
}

fn hex_range(s: &[u8], a: usize, n: usize) -> bool {
    if n != 64 { return false; }
    let mut i: usize = 0;
    while i < n {
        let b = s[a + i];
        if !((b >= 48 && b <= 57) || (b >= 97 && b <= 102)) { return false; }
        i += 1;
    }
    true
}

/// Line 43: `/^[0-9a-f]{64}$/` (JS `$` without the m flag matches only at the end).
pub fn is_secret(text: &str) -> bool {
    let s = text.as_bytes();
    hex_range(s, 0, s.len())
}

/// Line 200 precheck: `!isSecret(stored) || given.length !== stored.length` is false (given.length is the byte length).
pub fn webhook_precheck(stored: &str, given: &str) -> bool {
    if !is_secret(stored) { return false; }
    given.len() == stored.len()
}

/// Smoke entry: the number of `\n` separated candidates of `text` that are secrets.
pub fn secret_lines(text: &str) -> i64 {
    let s = text.as_bytes();
    let n = s.len();
    assert!(n <= 100_000_000);
    let mut i: usize = 0;
    let mut count: i64 = 0;
    while i < n {
        let start = i;
        while i < n && s[i] != 10 { i += 1; }
        if hex_range(s, start, i - start) { count += 1; }
        if i < n { i += 1; }
    }
    count
}
