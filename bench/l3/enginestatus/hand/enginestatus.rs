pub fn badge_kind(state: i64) -> i64 {
    if state <= 2 {
        return state;
    }
    if state <= 5 {
        return 3;
    }
    return 4;
}

pub fn badge_code(state: i64) -> i64 {
    return badge_kind(state) * 16 + state;
}

pub fn engine_wide(state: i64) -> bool {
    return state == 0 || state == 4 || state == 5;
}

pub fn installing_label(is_update: bool, phase: i64) -> i64 {
    if !is_update {
        return 7;
    }
    if phase == 3 {
        return 8;
    }
    return 9;
}

pub fn engine_state_label(state: i64, has_install: bool, is_update: bool, phase: i64) -> i64 {
    if has_install {
        return installing_label(is_update, phase);
    }
    return badge_code(state) % 16;
}

pub fn engine_badge(state: i64, has_install: bool, is_update: bool, phase: i64) -> i64 {
    if has_install {
        return installing_label(is_update, phase);
    }
    return badge_code(state);
}

pub fn detail_code(has_install: bool, is_update: bool, phase: i64) -> i64 {
    if !has_install {
        return 3;
    }
    if !is_update {
        return 0;
    }
    if phase == 3 {
        return 1;
    }
    return 2;
}

pub fn locate_flags(has_searched_i18n: bool, wire_count: i64, line_count: i64,
    explicit_unusable: bool, hide_install: bool, reveal: bool) -> i64 {
    let mut flags: i64 = 0;
    if has_searched_i18n {
        flags = flags + 1;
    }
    if wire_count >= 0 && wire_count == line_count {
        flags = flags + 2;
    }
    if explicit_unusable {
        flags = flags + 4;
    }
    if hide_install {
        flags = flags + 8;
    }
    if reveal {
        flags = flags + 16;
    }
    return flags;
}

fn locate_label(outcome: i64) -> &'static str {
    if outcome == 0 {
        return "없음";
    }
    if outcome == 1 {
        return "확장자 아님";
    }
    if outcome == 2 {
        return "링크 끊김";
    }
    if outcome == 3 {
        return "셈만";
    }
    if outcome == 4 {
        return "실행 권한 없음";
    }
    return "찾음";
}

pub fn result_wire_key(outcome: i64) -> i64 {
    return outcome;
}

pub fn line_plan(len: i64) -> i64 {
    if len < 40 {
        return 0;
    }
    if len == 40 {
        return 1;
    }
    return 2;
}

pub fn more_line() -> String {
    return String::from("후보가 더 있어 여기까지만 적었어.");
}

pub fn result_line(path: &str, outcome: i64) -> String {
    let label: &str = locate_label(outcome);
    let total: usize = path.len() + 5 + label.len();
    let mut capacity: usize = path.len();
    if total <= 1099511627776 {
        capacity = total;
    }
    let mut out: String = String::with_capacity(capacity);
    out.push_str(path);
    if total <= 1099511627776 {
        out.push_str(" — ");
        out.push_str(label);
    }
    return out;
}

fn fold_ascii(byte: u8) -> u8 {
    if byte >= 65 && byte <= 90 {
        return byte + 32;
    }
    return byte;
}

fn word_byte(byte: u8) -> bool {
    let folded: u8 = fold_ascii(byte);
    return (folded >= 97 && folded <= 122) || (byte >= 48 && byte <= 57) || byte == 95;
}

fn matches_at(bytes: &[u8], i: usize, needle: &[u8]) -> bool {
    if i > bytes.len() || needle.len() > bytes.len() - i {
        return false;
    }
    let mut j: usize = 0;
    while j < needle.len() {
        if fold_ascii(bytes[i + j]) != needle[j] {
            return false;
        }
        j = j + 1;
    }
    return true;
}

pub fn interpreter_missing(text: &str) -> bool {
    let bytes: &[u8] = text.as_bytes();
    let n: usize = bytes.len();
    let mut i: usize = 0;
    let mut armed: bool = false;
    while i < n {
        let byte: u8 = fold_ascii(bytes[i]);
        if byte == 10 {
            armed = false;
        }
        if (byte == 110 && (matches_at(bytes, i, "node: not found".as_bytes())
                || matches_at(bytes, i, "node 를 찾을 수 없".as_bytes())))
            || (byte == 101 && matches_at(bytes, i, "env: node".as_bytes()))
            || (byte == 115 && matches_at(bytes, i, "spawn node enoent".as_bytes()))
            || (byte == 99 && matches_at(bytes, i, "cannot find node".as_bytes()))
            || (byte == 39 && matches_at(bytes, i, "'node' is not recognized".as_bytes())) {
            return true;
        }
        // The long alternative spans every byte except LF.
        if byte == 110 && matches_at(bytes, i, "no such file or directory:".as_bytes()) {
            armed = true;
        }
        if armed && byte == 110 && n - i >= 4 && matches_at(bytes, i, "node".as_bytes())
            && (i == 0 || !word_byte(bytes[i - 1]))
            && (i + 4 == n || !word_byte(bytes[i + 4])) {
            return true;
        }
        i = i + 1;
    }
    return false;
}
