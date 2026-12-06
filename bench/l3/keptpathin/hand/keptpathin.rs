
fn digit(c: u8) -> bool { c >= b'0' && c <= b'9' }

fn lower_hex(c: u8) -> bool { digit(c) || (c >= b'a' && c <= b'f') }

fn lower(c: u8) -> u8 {
    if c >= b'A' && c <= b'Z' { c + 32 } else { c }
}

fn letter(c: u8) -> bool { lower(c) >= b'a' && lower(c) <= b'z' }

fn id_char(c: u8) -> bool { letter(c) || digit(c) || c == b'_' || c == b'-' }

fn ascii_at(s: &str, start: usize, word: &str, fold: bool) -> bool {
    let n = s.len();
    let m = word.len();
    if start > n || m > n - start { return false; }
    let mut i = 0;
    while i < m {
        let a = s.as_bytes()[start + i];
        let b = word.as_bytes()[i];
        if a != b && (!fold || lower(a) != lower(b)) { return false; }
        i += 1;
    }
    true
}

fn stem(s: &str, word: &str) -> bool {
    let m = word.len();
    m <= s.len() && ascii_at(s, 0, word, true) && (s.len() == m || s.as_bytes()[m] == b'.')
}

pub fn safe_id_ok(id: &str) -> bool {
    let n = id.len();
    if n == 0 || !id_char(id.as_bytes()[0]) || id.as_bytes()[n - 1] == b'.' { return false; }
    if stem(id, "con") || stem(id, "prn") || stem(id, "aux") || stem(id, "nul") {
        return false;
    }
    if n >= 4 && (n == 4 || id.as_bytes()[4] == b'.') {
        let c = id.as_bytes()[3];
        if c >= b'1' && c <= b'9' &&
            (ascii_at(id, 0, "com", true) || ascii_at(id, 0, "lpt", true))
        {
            return false;
        }
    }
    let mut i = 1;
    while i < n {
        let c = id.as_bytes()[i];
        if !id_char(c) && c != b'.' { return false; }
        i += 1;
    }
    true
}

pub fn blob_ok(blob: &str) -> bool {
    if blob.len() != 64 { return false; }
    let mut i = 0;
    while i < 64 {
        if !lower_hex(blob.as_bytes()[i]) { return false; }
        i += 1;
    }
    true
}

pub fn uuid_ok(value: &str) -> bool {
    if value.len() != 36 { return false; }
    let mut i = 0;
    while i < 36 {
        let c = value.as_bytes()[i];
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if c != b'-' { return false; }
        } else if !lower_hex(lower(c)) {
            return false;
        }
        i += 1;
    }
    true
}

fn sep(c: u8, backslash: bool) -> bool { c == b'/' || (backslash && c == b'\\') }

fn banned_part(path: &str, start: usize, end: usize) -> bool {
    (end - start == 2 && ascii_at(path, start, "..", false)) ||
        (end - start == 4 && ascii_at(path, start, ".git", true))
}

fn path_parts_ok(path: &str) -> bool {
    let n = path.len();
    let mut start = 0;
    let mut i = 0;
    while i < n {
        let c = path.as_bytes()[i];
        if c == 0 { return false; }
        if sep(c, true) {
            if banned_part(path, start, i) { return false; }
            start = i + 1;
        }
        i += 1;
    }
    !banned_part(path, start, n)
}

fn component_end(s: &str, start: usize, backslash: bool) -> usize {
    let n = s.len();
    let mut i = start;
    while i < n && !sep(s.as_bytes()[i], backslash) { i += 1; }
    i
}

fn skip_sep(s: &str, start: usize, backslash: bool) -> usize {
    let n = s.len();
    let mut i = start;
    while i < n && sep(s.as_bytes()[i], backslash) { i += 1; }
    i
}

pub fn relative_path(dir: &str, path: &str, backslash: bool) -> String {
    let n = path.len();
    if n == 0 || !path_parts_ok(path) { return String::new(); }
    let absolute = sep(path.as_bytes()[0], backslash);
    let mut base = if absolute { skip_sep(dir, 0, backslash) } else { dir.len() };
    let mut out = String::new();
    let mut i = 0;
    while i < n {
        let end = component_end(path, i, backslash);
        if end > i && !(end - i == 1 && path.as_bytes()[i] == b'.') {
            if base < dir.len() {
                let next = component_end(dir, base, backslash);
                if next - base != end - i || !path.is_char_boundary(i) ||
                    !path.is_char_boundary(end) || !ascii_at(dir, base, &path[i..end], backslash)
                {
                    return String::new();
                }
                base = skip_sep(dir, next, backslash);
            } else if path.is_char_boundary(i) && path.is_char_boundary(end) {
                if !out.is_empty() { out.push('/'); }
                out.push_str(&path[i..end]);
            }
        }
        i = if end == n { n } else { end + 1 };
    }
    if base != dir.len() { return String::new(); }
    out
}

pub fn walk_code(facts: &[i64]) -> i64 {
    let n = facts.len();
    let mut i = 0;
    while i < n {
        let fact = facts[i];
        if fact == 2 { return 0; }
        if fact != 0 { return 1; }
        i += 1;
    }
    0
}

pub fn strictly_below(rel: &str, backslash: bool) -> bool {
    let n = rel.len();
    if n == 0 || sep(rel.as_bytes()[0], backslash) { return false; }
    if n >= 2 && rel.as_bytes()[0] == b'.' && rel.as_bytes()[1] == b'.' &&
        (n == 2 || rel.as_bytes()[2] == if backslash { b'\\' } else { b'/' })
    {
        return false;
    }
    !(backslash && n >= 3 && letter(rel.as_bytes()[0]) &&
        rel.as_bytes()[1] == b':' && sep(rel.as_bytes()[2], true))
}

pub fn path_limit() -> i64 { 200 }
pub fn turn_limit() -> i64 { 64 * 1024 * 1024 }
pub fn path_limit_hit(entries_len: i64) -> bool { entries_len >= path_limit() }
pub fn turn_left(used: i64) -> i64 { turn_limit() - used }
pub fn over_limit(size: i64, used: i64, limited: bool) -> bool {
    limited && size > turn_left(used)
}
