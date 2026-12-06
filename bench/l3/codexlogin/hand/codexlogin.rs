fn match_at(text: &str, i: usize, pattern: &str, fold: bool) -> bool {
    if pattern.len() > text.len() - i {
        return false;
    }
    let mut j = 0;
    while j < pattern.len() {
        let byte = text.as_bytes()[i + j];
        let byte = if fold { byte.to_ascii_lowercase() } else { byte };
        if byte != pattern.as_bytes()[j] {
            return false;
        }
        j += 1;
    }
    true
}

fn code_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

// ECMAScript WhiteSpace and LineTerminator encoded as UTF-8.
fn js_space(text: &str, i: usize) -> bool {
    match &text.as_bytes()[i..] {
        [9..=13 | 32, ..] | [194, 160, ..] | [225, 154, 128, ..] |
        [226, 128, 128..=138 | 168 | 169 | 175, ..] | [226, 129, 159, ..] |
        [227, 128, 128, ..] | [239, 187, 191, ..] => true,
        _ => false,
    }
}

fn replace_pass(text: &str, pattern: &str, replacement: &str, mode: i64) -> String {
    let mut out = String::new();
    let mut start = 0;
    let mut i = 0;
    while i < text.len() {
        if text.is_char_boundary(i) && match_at(text, i, pattern, mode != 0) {
            let mut end = i + pattern.len();
            if mode == 1 {
                while end < text.len() && code_byte(text.as_bytes()[end]) {
                    end += 1;
                }
            }
            if mode == 2 {
                while end < text.len() && !js_space(text, end) {
                    end += 1;
                }
            }
            if (mode == 0 || end > i + pattern.len()) && text.is_char_boundary(end) {
                out.push_str(&text[start..i]);
                out.push_str(replacement);
                start = end;
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&text[start..]);
    out
}

fn cap_offset(text: &str) -> usize {
    let mut units = 0;
    let mut i = 0;
    while i < text.len() {
        if text.is_char_boundary(i) {
            let width = if text.as_bytes()[i] >= 240 { 2 } else { 1 };
            if units + width > 300 {
                return i;
            }
            units += width;
        }
        i += 1;
    }
    i
}

fn scrub_patterns(text: &str) -> String {
    let query = replace_pass(text, "user_code=", "user_code=***", 1);
    replace_pass(&query, "https://auth.openai.com/", "https://auth.openai.com/…", 2)
}

pub fn scrub(text: &str, code: &str) -> String {
    if code.is_empty() {
        return scrub_patterns(text);
    }
    let first = replace_pass(text, code, "***", 0);
    scrub_patterns(&first)
}

fn capped(clean: &str) -> String {
    clean[..cap_offset(clean)].to_owned()
}

pub fn redact(text: &str, code: &str) -> String {
    let clean = scrub(text, code);
    capped(&clean)
}

pub fn policy_verdict(managed: bool, allowed: i64) -> i64 {
    if managed { return 1; }
    if allowed == 1 { return 2; }
    0
}

pub fn begin_attempt(previous: i64) -> i64 {
    previous + 1
}

pub fn attempt_current(previous: i64, attempt: i64) -> bool {
    previous == attempt
}

pub fn logged_in(account: i64) -> bool {
    account == 2
}

pub fn cleanup_error_kind(blocked: bool, message: &str, marker: &str) -> i64 {
    if blocked { return 2; }
    if marker.is_empty() { return 1; }
    let mut i = 0;
    while i < message.len() {
        if match_at(message, i, marker, false) { return 1; }
        i += 1;
    }
    0
}

pub fn prioritize_account_error(blocked: bool, has_wire: bool) -> i64 {
    if !blocked { return 0; }
    if has_wire { return 2; }
    1
}

pub fn server_note_code(state: i64) -> i64 {
    if state == 0 { return 0; }
    if state == 1 { return 1; }
    2
}

pub fn login_cancelled(aborted: bool, current: bool) -> bool {
    aborted || !current
}
