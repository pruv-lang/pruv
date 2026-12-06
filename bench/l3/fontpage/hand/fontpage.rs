pub fn page_start(offset: i64, is_int: bool) -> i64 {
    if is_int && offset > 0 { offset } else { 0 }
}

pub fn page_size(limit: i64, is_int: bool) -> i64 {
    if is_int { limit.clamp(1, 500) } else { 100 }
}

pub fn page_next(start: i64, shown: i64, total: i64) -> i64 {
    if start >= total || shown >= total - start { -1 } else { start + shown }
}

fn trimmed(name: &str) -> &[u8] {
    let bytes = name.as_bytes();
    let space = |b| b == b' ' || matches!(b, 9..=13);
    let mut lo: usize = 0;
    let mut hi: usize = bytes.len();
    while lo < hi && space(bytes[lo]) {
        lo += 1;
    }
    while lo < hi && space(bytes[hi - 1]) {
        hi -= 1;
    }
    &bytes[lo..hi]
}

pub fn font_key(name: &str) -> String {
    let mut bytes = trimmed(name).to_vec();
    bytes.make_ascii_lowercase();
    String::from_utf8(bytes).expect("ASCII folding preserves UTF-8")
}

pub fn font_has(installed: &[String], key: &str) -> i64 {
    let needle = trimmed(key);
    for family in installed {
        if family == key {
            return 1;
        }
        let bytes = trimmed(family);
        if bytes.len() != needle.len() {
            continue;
        }
        let mut i: usize = 0;
        while i < bytes.len() && bytes[i].eq_ignore_ascii_case(&needle[i]) {
            i += 1;
        }
        if i == bytes.len() {
            return 1;
        }
    }
    0
}

pub fn absent(installed: &[String], key: &str) -> i64 {
    1 - font_has(installed, key)
}
