// LMAP-CS hand Rust: Lair 17101ad5 src/backend/delegation-paths.ts (safeParts l5, inScope l12, clipText l15).
// The shape root.pruv copies (run.py checks the fn names in order). Paths and texts are UTF-8, scanned by byte; the
// TS UTF-16 counts are counted from the bytes once. `win` stands for the host OS of `node:path` `isAbsolute`.

// the TS `4096` path cap (UTF-16 units)
pub fn path_cap() -> i64 {
    4096
}

// UTF-16 units of a UTF-8 text: one per char, two for a 4-byte char
fn utf16_len(t: &[u8]) -> i64 {
    let mut n: i64 = 0;
    let mut i = 0;
    while i < t.len() {
        let b = t[i];
        if b < 128 || b >= 192 {
            n += 1;
        }
        if b >= 240 {
            n += 1;
        }
        i += 1;
    }
    n
}

// `path.win32.isAbsolute` beyond a leading separator: an ASCII drive letter, ':' and '/'
fn drive_abs(p: &[u8]) -> bool {
    p.len() > 2 && ((p[0] >= b'a' && p[0] <= b'z') || (p[0] >= b'A' && p[0] <= b'Z')) && p[1] == b':' && p[2] == b'/'
}

// a part p[a..e] is not '', '.', '..' and not '.git' in any ASCII case
fn part_ok(p: &[u8], a: usize, e: usize) -> bool {
    let k = e - a;
    if k == 0 {
        return false;
    }
    if p[a] == b'.' && (k == 1 || (k == 2 && p[a + 1] == b'.')) {
        return false;
    }
    if k == 4
        && p[a] == b'.'
        && (p[a + 1] == b'g' || p[a + 1] == b'G')
        && (p[a + 2] == b'i' || p[a + 2] == b'I')
        && (p[a + 3] == b't' || p[a + 3] == b'T')
    {
        return false;
    }
    true
}

// the head checks of safeParts: not empty, at most 4096 units, not absolute for the host OS
fn head_ok(p: &[u8], win: bool) -> bool {
    let n = p.len() as i64;
    if n == 0 {
        return false;
    }
    if n > path_cap() && utf16_len(p) > path_cap() {
        return false;
    }
    !(p[0] == b'/' || (win && drive_abs(p)))
}

/// `Boolean(safeParts(path))`
pub fn safe_parts_ok(path: &str, win: bool) -> bool {
    let p = path.as_bytes();
    if !head_ok(p, win) {
        return false;
    }
    let mut a = 0;
    let mut i = 0;
    while i < p.len() {
        let b = p[i];
        if b == 0 || b == b'\\' {
            return false;
        }
        if b == b'/' {
            if !part_ok(p, a, i) {
                return false;
            }
            a = i + 1;
        }
        i += 1;
    }
    part_ok(p, a, p.len())
}

/// `safeParts(path) ?? []` (LG-11: never empty when safe)
pub fn safe_parts(path: &str, win: bool) -> Vec<String> {
    let p = path.as_bytes();
    let mut out: Vec<String> = Vec::new();
    if !head_ok(p, win) {
        return out;
    }
    let mut a = 0;
    let mut i = 0;
    while i < p.len() {
        let b = p[i];
        if b == 0 || b == b'\\' {
            return Vec::new();
        }
        if b == b'/' {
            if !part_ok(p, a, i) {
                return Vec::new();
            }
            out.push(path[a..i].to_string());
            a = i + 1;
        }
        i += 1;
    }
    if !part_ok(p, a, p.len()) {
        return Vec::new();
    }
    out.push(path[a..].to_string());
    out
}

/// `inScope(path, scopeRel)`
pub fn in_scope(path: &str, scope_rel: &str, win: bool) -> bool {
    if !safe_parts_ok(path, win) {
        return false;
    }
    let p = path.as_bytes();
    let s = scope_rel.as_bytes();
    if s.is_empty() {
        return true;
    }
    if p.len() < s.len() || (p.len() > s.len() && p[s.len()] != b'/') {
        return false;
    }
    let mut i = 0;
    while i < s.len() {
        if p[i] != s[i] {
            return false;
        }
        i += 1;
    }
    true
}

// the byte offset where UTF-16 unit `k` starts, moved back before a pair cut in its middle (KD-1)
fn unit_cut(t: &[u8], k: i64) -> usize {
    let mut u: i64 = 0;
    let mut i = 0;
    while i < t.len() {
        let b = t[i];
        if b < 128 || b >= 192 {
            let w = if b >= 240 { 2 } else { 1 };
            if u + w > k {
                return i;
            }
            u += w;
        }
        i += 1;
    }
    t.len()
}

/// `clipText(text, max)`: at most `max` UTF-16 units, '…' at the end when cut (max >= 1, KD-2)
pub fn clip_text(text: &str, max: i64) -> String {
    let t = text.as_bytes();
    if (t.len() as i64) <= max || utf16_len(t) <= max {
        return text.to_string();
    }
    let c = unit_cut(t, max - 1);
    let mut out = String::with_capacity(c + 3);
    out.push_str(&text[..c]);
    out.push('…');
    out
}
