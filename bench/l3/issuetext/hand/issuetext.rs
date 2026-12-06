fn units(byte: u8) -> usize {
    if byte >= 240 { 2 } else { 1 }
}

fn next(s: &str, i: usize) -> usize {
    let mut end = i + 1;
    while !s.is_char_boundary(end) { end += 1; }
    end
}

fn control(byte: u8) -> bool { byte < 32 || byte == 127 }

fn clean_control(c: &str, byte: u8) -> bool {
    control(byte) || matches!(c, "\u{85}" | "\u{2028}" | "\u{2029}")
}

fn whitespace(c: &str, byte: u8) -> bool {
    (9..=13).contains(&byte) || byte == 32 || ("\u{2000}"..="\u{200a}").contains(&c) ||
        matches!(c, "\u{a0}" | "\u{1680}" | "\u{2028}" | "\u{2029}" |
                    "\u{202f}" | "\u{205f}" | "\u{3000}" | "\u{feff}")
}

fn clip(s: &str, max: usize) -> usize {
    let b = s.as_bytes();
    let (mut i, mut left) = (0, max);
    while i < b.len() {
        let width = units(b[i]);
        if width > left { break; }
        left -= width;
        i = next(s, i);
    }
    i
}

pub fn slice_units(s: &str, max: usize) -> String { s[..clip(s, max)].to_owned() }

pub fn clean_str(s: &str, max: usize) -> String {
    let b = s.as_bytes();
    let mut out = String::new();
    let (mut i, mut left, mut in_run) = (0, max, false);
    while i < b.len() {
        let byte = b[i];
        let width = units(byte);
        if width > left { break; }
        left -= width;
        let end = next(s, i);
        let scalar = &s[i..end];
        if clean_control(scalar, byte) {
            if !in_run { out.push(' '); }
            in_run = true;
        } else {
            out.push_str(scalar);
            in_run = false;
        }
        i = end;
    }
    out
}

fn crlf(b: &[u8], i: usize) -> bool { b[i] == 13 && i + 1 < b.len() && b[i + 1] == 10 }

pub fn cut_text(s: &str, max: usize) -> String {
    let b = s.as_bytes();
    let mut out = String::new();
    let (mut i, mut left) = (0, max);
    while i < b.len() {
        if crlf(b, i) { i += 1; }
        let width = units(b[i]);
        if width > left { break; }
        left -= width;
        let end = next(s, i);
        out.push_str(&s[i..end]);
        i = end;
    }
    out
}

pub fn cut_truncated(s: &str, max: usize) -> bool {
    let b = s.as_bytes();
    let (mut i, mut left) = (0, max);
    while i < b.len() {
        if crlf(b, i) { i += 1; }
        let width = units(b[i]);
        if width > left { return true; }
        left -= width;
        i = next(s, i);
    }
    false
}

fn letter(byte: u8) -> bool { byte.is_ascii_alphabetic() }
fn digit(byte: u8) -> bool { byte.is_ascii_digit() }

fn key_ok(s: &str, jira: bool) -> bool {
    let b = s.as_bytes();
    if b.len() < 3 || !letter(b[0]) { return false; }
    let mut i = 1;
    while i < b.len() && (letter(b[i]) || digit(b[i]) || (jira && b[i] == b'_')) { i += 1; }
    if i >= b.len() - 1 || b[i] != b'-' { return false; }
    b[i + 1..].iter().copied().all(digit)
}

pub fn linear_key_ok(s: &str) -> bool { key_ok(s, false) }
pub fn jira_key_ok(s: &str) -> bool { key_ok(s, true) }

fn lower_hex(byte: u8) -> bool { digit(byte) || (b'a'..=b'f').contains(&byte) }

pub fn token_stamp_ok(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(lower_hex)
}

fn cloud_id_at(s: &str, start: usize) -> bool {
    let b = &s.as_bytes()[start..];
    (8..=64).contains(&b.len()) && b.iter().all(|&byte| letter(byte) || digit(byte) || byte == b'-')
}

pub fn cloud_id_ok(s: &str) -> bool { cloud_id_at(s, 0) }

fn matches_at(s: &str, needle: &str, start: usize) -> bool {
    let b = s.as_bytes();
    let n = needle.as_bytes();
    if n.len() > b.len() - start { return false; }
    for i in 0..n.len() {
        if b[start + i] != n[i] { return false; }
    }
    true
}

pub fn api_base_ok(s: &str) -> bool {
    let prefix = "https://api.atlassian.com/ex/jira/";
    matches_at(s, prefix, 0) && cloud_id_at(s, prefix.len())
}

pub fn email_ok(s: &str) -> bool {
    let b = s.as_bytes();
    let (mut i, mut left, mut at) = (0, 320, false);
    while i < b.len() {
        let byte = b[i];
        let width = units(byte);
        if width > left { return false; }
        left -= width;
        let end = next(s, i);
        if whitespace(&s[i..end], byte) { return false; }
        if byte == b'@' {
            if at || i == 0 || end == b.len() { return false; }
            at = true;
        }
        i = end;
    }
    at
}

pub fn status_code(status: i64) -> i64 {
    match status {
        401 => 1,
        403 => 2,
        404 => 3,
        429 => 4,
        _ => 5,
    }
}

fn contains(s: &str, needle: &str) -> bool {
    (0..s.len()).any(|i| matches_at(s, needle, i))
}

pub fn linear_error_code(status: i64, type_lower: &str) -> i64 {
    if status == 401 || contains(type_lower, "authentication") { return 1; }
    if status == 403 || contains(type_lower, "forbidden") { return 2; }
    if status == 429 || contains(type_lower, "ratelimit") { return 4; }
    if status >= 400 && status != 400 { return 10 + status_code(status); }
    6
}

fn quote_into(mut out: String, s: &str) -> String {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let byte = b[i];
        let end = next(s, i);
        if control(byte) {
            out.push(' ');
        } else {
            if byte == b'\\' || byte == b'"' { out.push('\\'); }
            out.push_str(&s[i..end]);
        }
        i = end;
    }
    out
}

pub fn jira_quote(s: &str) -> String { quote_into(String::new(), s) }

fn trim_start(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let end = next(s, i);
        if !whitespace(&s[i..end], b[i]) { break; }
        i = end;
    }
    i
}

fn trim_end(s: &str) -> usize {
    let b = s.as_bytes();
    let mut end = b.len();
    while end > 0 {
        let mut start = end - 1;
        while !s.is_char_boundary(start) { start -= 1; }
        if !whitespace(&s[start..end], b[start]) { break; }
        end = start;
    }
    end
}

fn query_view(s: &str) -> &str {
    let rest = &s[trim_start(s)..];
    let trimmed = &rest[..trim_end(rest)];
    let clipped = &trimmed[..clip(trimmed, 200)];
    &clipped[..trim_end(clipped)]
}

pub fn search_query(s: &str) -> String { query_view(s).to_owned() }

pub fn jql(s: &str) -> String {
    let query = query_view(s);
    if query.is_empty() {
        return "assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC".into();
    }
    if jira_key_ok(query) {
        let mut out = String::from("key = \"");
        for byte in query.bytes() { out.push(char::from(byte.to_ascii_uppercase())); }
        out.push('"');
        return out;
    }
    let mut out = quote_into(String::from("text ~ \""), query);
    out.push_str("\" AND statusCategory != Done ORDER BY updated DESC");
    out
}

pub fn tenant_ok(status: i64, valid_id: bool) -> bool { status == 200 && valid_id }
