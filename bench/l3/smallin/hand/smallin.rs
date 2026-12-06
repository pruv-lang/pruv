// ID and UTF-16 checks from viewinput, with native byte and index types.
fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }
fn lower_hex(c: u8) -> bool { return digit(c) || (c >= 97 && c <= 102); }
fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}

fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

fn width(c: u8) -> i64 {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

fn utf16_fits(s: &str, max: i64) -> bool {
    let n = s.len();
    if max < 0 { return false; }
    if n as u64 <= max as u64 { return true; }
    let mut units: i64 = 0;
    let mut i: usize = 0;
    while i < n {
        let w = width(s.as_bytes()[i]);
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

fn safe_max() -> i64 { return 9_007_199_254_740_991; }
fn cli_max() -> i64 { return 200; }
fn key_max() -> i64 { return 100; }
fn changes_max() -> usize { return 64; }

// Lair b7af0679. The host supplies shape facts and retains original values.
pub fn session_parent_verdict(kind: i64, object: bool, session: &str, other: &str) -> i64 {
    if kind < 1 || kind > 5 { return 1; }
    if !object { return 2; }
    if !id_ok(session) { return 3; }
    if kind == 1 && !id_ok(other) { return 4; }
    if kind == 5 && !id_ok(other) { return 5; }
    return 0;
}

pub fn command_allows_verdict(kind: i64, object: bool, session: &str, allow: &str,
                             present: bool, integer: bool, offset: i64) -> i64 {
    if kind < 1 || kind > 2 { return 1; }
    if !object { return 2; }
    if !id_ok(session) { return 3; }
    if kind == 1 && present && (!integer || offset < 0 || offset > safe_max()) { return 4; }
    if kind == 2 && !id_ok(allow) { return 5; }
    return 0;
}

pub fn attachment_clips_verdict(kind: i64, object: bool, session: &str, target: &str,
                                included_bool: bool) -> i64 {
    if kind < 1 || kind > 2 { return 1; }
    if !object { return 2; }
    if !id_ok(session) { return 3; }
    if !id_ok(target) {
        if kind == 1 { return 4; }
        return 5;
    }
    if kind == 2 && !included_bool { return 6; }
    return 0;
}

pub fn cli_verdict(object: bool, present: bool, number: bool, integer: bool, limit: i64) -> i64 {
    if !object { return 2; }
    if !present { return 0; }
    if !number { return 3; }
    if !integer { return 4; }
    if limit < 1 { return 5; }
    if limit > cli_max() { return 6; }
    return 0;
}

pub fn settings_compare_verdict(kind: i64, object: bool, array: bool, keys: &[String],
                                 facts: &[i64], confirmed: bool) -> i64 {
    assert_eq!(keys.len(), facts.len());
    if kind == 1 { return 0; }
    if kind != 2 { return 1; }
    if !object { return 2; }
    if !array { return 3; }
    let mut i: usize = 0;
    while i < keys.len() {
        if facts[i] == 1 { return 4; }
        if facts[i] == 2 { return 5; }
        if !utf16_fits(&keys[i], key_max()) { return 6; }
        if facts[i] == 3 { return 7; }
        i = i + 1;
    }
    if keys.len() > changes_max() { return 8; }
    if !confirmed { return 9; }
    return 0;
}

pub fn budget_verdict(object: bool, session: &str, budget: &str, choice: i64, size: i64) -> i64 {
    if !object { return 2; }
    if !id_ok(session) { return 3; }
    if !id_ok(budget) { return 4; }
    if choice != 1 && choice != 2 { return 5; }
    if size < 0 || size > 5 { return 6; }
    return 0;
}

pub fn session_approval_verdict(object: bool, session: &str, approval: i64) -> i64 {
    if !object { return 2; }
    if !id_ok(session) { return 3; }
    if approval < 0 || approval > 3 { return 4; }
    return 0;
}
