pub fn timeout_ms() -> i64 { 10000 }
pub fn max_output() -> i64 { 4096 }
pub fn cache_ms() -> i64 { 600000 }
pub fn cache_failed_ms() -> i64 { 60000 }
pub fn cache_limit() -> i64 { 8 }
pub fn max_policy_files() -> i64 { 500 }
pub fn max_policy_bytes() -> i64 { 1048576 }

fn at(bytes: &[u8], start: usize, pattern: &str) -> bool {
    let needle = pattern.as_bytes();
    if needle.len() > bytes.len() - start { return false; }
    let mut i = 0;
    while i < needle.len() {
        if bytes[start + i] != needle[i] { return false; }
        i += 1;
    }
    true
}

fn contains(text: &str, pattern: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if at(bytes, i, pattern) { return true; }
        i += 1;
    }
    false
}

pub fn argument_rejected(text: &str) -> bool {
    contains(text, "error: unexpected argument '-P'")
        || contains(text, "error: unexpected argument '--permission-profile'")
        || contains(text, "error: unexpected argument '-C'")
        || contains(text, "error: unexpected argument '--cd'")
        || contains(text, "error: unrecognized subcommand")
        || contains(text, "error: the following required arguments were not provided")
}

pub fn classify_code(code: i64, problem_len: i64, output: &str, bwrap_state: i64,
                     restricted: bool, apt: bool, extra_present: bool, policy: i64) -> i64 {
    if problem_len == 0 && code == 0 { return 0; }
    if problem_len != 0 { return 1; }
    if !contains(output, "bwrap") { return 1; }
    if bwrap_state == 0 {
        if apt { return 3; }
        return 2;
    }
    if !restricted { return 4; }
    if !contains(output, "setting up uid map: Permission denied")
        && !contains(output, "loopback: Failed RTM_NEWADDR") { return 5; }
    if bwrap_state != 1 { return 6; }
    if policy == 0 { return 7; }
    if policy == 2 { return 8; }
    if !extra_present && apt { return 10; }
    9
}

struct Span { start: usize, end: usize, next: usize }

fn next_span(bytes: &[u8], from: usize) -> Span {
    let mut i = from;
    let mut start = from;
    let mut end = from;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 10 && start < end { break; }
        if !((9 <= b && b <= 13) || b == 32) {
            if start == end { start = i; }
            end = i + 1;
        }
        i += 1;
    }
    Span { start, end, next: i }
}

struct Cut { end: usize, left: i64 }

fn cut(bytes: &[u8], start: usize, end: usize, budget: i64) -> Cut {
    let mut i = start;
    let mut left: i64 = budget;
    while i < end {
        let b = bytes[i];
        let mut units: i64 = 0;
        if b < 128 || b >= 192 { units = 1; }
        if b >= 240 { units = 2; }
        if units > left { break; }
        left -= units;
        i += 1;
    }
    Cut { end: i, left }
}

pub struct Line { pub start: i64, pub len: i64, pub second: i64, pub second_len: i64, pub join: bool }

pub fn first_line(text: &str) -> Line {
    let bytes = text.as_bytes();
    let first = next_span(bytes, 0);
    let kept = cut(bytes, first.start, first.end, 200);
    let mut join = false;
    let mut second: i64 = 0;
    let mut second_len: i64 = 0;
    if kept.end == first.end && kept.left > 0 && first.start < first.end
        && bytes[first.end - 1] == 58 {
        let next = next_span(bytes, first.next);
        if next.start < next.end {
            let tail = cut(bytes, next.start, next.end, kept.left - 1);
            join = true;
            second = next.start as i64;
            second_len = tail.end as i64 - next.start as i64;
        }
    }
    Line { start: first.start as i64, len: kept.end as i64 - first.start as i64, second, second_len, join }
}

pub fn cache_fresh(age_ms: i64, failed: bool) -> bool {
    if failed { return age_ms < cache_failed_ms(); }
    age_ms < cache_ms()
}

pub fn remember_order(order: &[i64], key: i64) -> Vec<i64> {
    let mut existing: usize = 0;
    while existing < order.len() {
        if order[existing] == key { break; }
        existing += 1;
    }
    let mut first: usize = 0;
    if existing == order.len() && order.len() == cache_limit() as usize { first = 1; }
    let mut i: usize = first;
    let mut result: Vec<i64> = Vec::new();
    while i < order.len() {
        if i != existing { result.push(order[i]); }
        i += 1;
    }
    result.push(key);
    result
}
