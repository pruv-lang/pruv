fn space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t'..=b'\r')
}

fn trim_start(bytes: &[u8], mut lo: usize, hi: usize) -> usize {
    while lo < hi && space(bytes[lo]) {
        lo += 1;
    }
    lo
}

fn trim_end(bytes: &[u8], lo: usize, mut hi: usize) -> usize {
    while hi > lo && space(bytes[hi - 1]) {
        hi -= 1;
    }
    hi
}

pub fn has_first_line(regular: bool, size: i64) -> i64 {
    i64::from(regular && size <= 4096)
}

pub fn first_line(text: &str, regular: bool, size: i64) -> String {
    if has_first_line(regular, size) == 0 {
        return String::new();
    }
    let bytes = text.as_bytes();
    let end = bytes.iter().position(|&b| b == b'\n').unwrap_or(bytes.len());
    let lo = trim_start(bytes, 0, end);
    let hi = trim_end(bytes, lo, end);
    text[lo..hi].to_owned()
}

fn head_span(text: &str) -> (i64, usize, usize) {
    let bytes = text.as_bytes();
    let n = bytes.len();
    if bytes.starts_with(b"ref:") {
        let mut lo = trim_start(bytes, 4, n);
        let hi = trim_end(bytes, lo, n);
        if bytes[lo..hi].starts_with(b"refs/heads/") {
            lo += 11;
        }
        return if lo == hi { (0, 0, 0) } else { (1, lo, hi) };
    }
    if n < 40 || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return (0, 0, 0);
    }
    (2, 0, 7)
}

pub fn head_kind(text: &str) -> i64 {
    head_span(text).0
}

pub fn head_branch(text: &str) -> String {
    let (_, lo, hi) = head_span(text);
    text[lo..hi].to_owned()
}

fn linked_start(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    if !bytes.starts_with(b"gitdir:") {
        return None;
    }
    let lo = trim_start(bytes, 7, bytes.len());
    if lo == bytes.len() {
        return None;
    }
    for i in lo..bytes.len() {
        if matches!(bytes[i], b'\n' | b'\r') ||
            bytes[i..].starts_with(&[226, 128, 168]) ||
            bytes[i..].starts_with(&[226, 128, 169])
        {
            return None;
        }
    }
    Some(lo)
}

pub fn has_linked_gitdir(text: &str) -> i64 {
    i64::from(linked_start(text).is_some())
}

pub fn linked_gitdir(text: &str) -> String {
    let Some(lo) = linked_start(text) else { return String::new(); };
    let hi = trim_end(text.as_bytes(), lo, text.len());
    text[lo..hi].to_owned()
}

fn sep(byte: u8, win: i64) -> bool {
    byte == b'/' || (win == 1 && byte == b'\\')
}

fn drive(bytes: &[u8], win: i64) -> usize {
    if win == 1 && bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return 2;
    }
    0
}

fn basename_span(bytes: &[u8], win: i64) -> (usize, usize) {
    let base = drive(bytes, win);
    let mut hi = bytes.len();
    while hi > base && sep(bytes[hi - 1], win) {
        hi -= 1;
    }
    let mut lo = hi;
    while lo > base && !sep(bytes[lo - 1], win) {
        lo -= 1;
    }
    (lo, hi)
}

pub fn repo_root(text: &str, win: i64) -> String {
    let bytes = text.as_bytes();
    let (lo, hi) = basename_span(bytes, win);
    if &bytes[lo..hi] != b".git" {
        return text.to_owned();
    }
    if win == 1 && lo >= 3 && sep(bytes[0], win) && sep(bytes[1], win) {
        let cuts = bytes[2..lo - 1].iter().filter(|&&byte| sep(byte, win)).take(2).count();
        if cuts == 0 {
            return text.to_owned();
        }
        if cuts == 1 {
            return text[..lo].to_owned();
        }
    }
    if lo == 1 || (lo == 3 && drive(bytes, win) == 2) {
        return text[..lo].to_owned();
    }
    if lo > 0 {
        return text[..lo - 1].to_owned();
    }
    text.to_owned()
}

pub fn repo_name(text: &str, win: i64) -> String {
    let (lo, hi) = basename_span(text.as_bytes(), win);
    if text.as_bytes()[lo..hi].ends_with(b".git") {
        return text[lo..hi - 4].to_owned();
    }
    text[lo..hi].to_owned()
}

pub fn repo_key(text: &str, win: i64) -> String {
    if win == 1 {
        return text.to_ascii_lowercase();
    }
    text.to_owned()
}

pub fn verdict(kind: i64, linked: bool) -> i64 {
    if kind == 1 {
        return 1;
    }
    if kind == 2 && linked {
        return 2;
    }
    0
}
