fn tail_matches(code: &str, start: usize, underscore: bool) -> bool {
    let mut i = start;
    while i < code.len() {
        let byte = code.as_bytes()[i];
        if !((65 <= byte && byte <= 90) || (48 <= byte && byte <= 57) || (underscore && byte == 95)) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn system_code_shape(code: &str) -> i64 {
    let n = code.len();
    let bytes = code.as_bytes();
    if 6 <= n && n <= 64 && bytes[0] == 69 && bytes[1] == 82 && bytes[2] == 82 && bytes[3] == 95 {
        if tail_matches(code, 4, true) { return 1; }
        return 0;
    }
    if 3 <= n && n <= 21 && bytes[0] == 69 && tail_matches(code, 1, false) {
        return 1;
    }
    0
}

pub fn code_missing(code: &str) -> i64 {
    if code == "ENOENT" || code == "ENOTDIR" { return 1; }
    0
}

pub fn refusal_kind(has_code: bool, code_known: bool, code: &str) -> i64 {
    if has_code && code_known { return 0; }
    if has_code && code_missing(code) == 1 { return 1; }
    if has_code && system_code_shape(code) == 1 { return 2; }
    3
}

pub fn lower_rules(code: &str, contract: i64) -> i64 {
    if contract < 2 && (code == "rules-conflict" || code == "rules-revision-required") { return 1; }
    0
}

pub fn phone_lower(code: &str, screen_code: bool, phone_code: bool, contract: i64) -> i64 {
    if screen_code && !phone_code { return 1; }
    lower_rules(code, contract)
}

fn is_space(byte: u8) -> bool {
    byte == 32 || (9 <= byte && byte <= 13)
}

fn trim_left(text: &str) -> usize {
    let mut lo = 0;
    while lo < text.len() && is_space(text.as_bytes()[lo]) {
        lo += 1;
    }
    lo
}

fn trim_right(text: &str, lo: usize) -> usize {
    let mut hi = text.len();
    while hi > lo && is_space(text.as_bytes()[hi - 1]) {
        hi -= 1;
    }
    hi
}

pub fn owner_verdict(has_binary: bool, status_ok: bool, running: bool, tagged: bool, has_user_id: bool, has_login: bool, login: &str) -> i64 {
    if !has_binary { return 1; }
    if !status_ok { return 2; }
    if !running { return 3; }
    if tagged { return 4; }
    if !has_user_id || !has_login || trim_left(login) == login.len() { return 5; }
    0
}

pub fn owner_login(text: &str) -> String {
    let lo = trim_left(text);
    let hi = trim_right(text, lo);
    let mut out = String::with_capacity(hi - lo);
    let mut i = lo;
    while i < hi {
        let byte = text.as_bytes()[i];
        if 65 <= byte && byte <= 90 {
            out.push(char::from(byte + 32));
            i += 1;
        } else {
            let start = i;
            i += 1;
            while i < hi && !text.is_char_boundary(i) {
                i += 1;
            }
            out.push_str(&text[start..i]);
        }
    }
    out
}
