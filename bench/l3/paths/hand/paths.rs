// LMAP-C / LMAP-ZR hand Rust: the pure path/string logic of Lair dc75b4738.
//   src/backend/workspace-scan.ts       listable (SKIPPED_DIRECTORIES, nameParts)
//   src/backend/project-relocate/map.ts createPathMap (posix; withinPath from src/backend/path-compare.ts)
//   src/terminal/process-id.ts          the text parts of readProcessStartId / readBootId (UNKNOWN_ID)
// Strings are UTF-8 &str read as bytes. Every split point is an ASCII byte, so byte offsets give the same pieces as the
// UTF-16 offsets the TS uses. The separator, posix and map sections are the text of bench/l3/relocrows/hand/relocrows.rs.
#![allow(dead_code)]

// ------------------------------------------------------------------ shared separator rule (later file pieces reuse it)
/// Path separator of one OS: '/' everywhere, '\' too on Windows.
pub fn is_sep(windows: bool, b: u8) -> bool {
    b == b'/' || (windows && b == b'\\')
}

/// End of the segment that starts at `i`: the next separator or the end.
pub fn seg_end(p: &[u8], windows: bool, i: usize) -> usize {
    let mut j = i;
    while j < p.len() && !is_sep(windows, p[j]) {
        j += 1;
    }
    j
}

// ------------------------------------------------------------------ workspace-scan.ts listable
fn skipped_dir(p: &str, a: usize, b: usize) -> bool {
    let s = &p.as_bytes()[a..b];
    s == b"node_modules" || s == b"__pycache__" || s == b"venv"
}

/// A name is listable when no non-empty segment starts with '.', and no segment before the last non-empty one is a
/// skipped directory.
pub fn listable(name: &str, windows: bool) -> bool {
    let p = name.as_bytes();
    let mut end = p.len();
    while end > 0 && is_sep(windows, p[end - 1]) {
        end -= 1;
    }
    let mut i = 0;
    while i < end {
        let e = seg_end(p, windows, i);
        if e > i {
            if p[i] == b'.' {
                return false;
            }
            if e < end && skipped_dir(name, i, e) {
                return false;
            }
        }
        i = e + 1;
    }
    true
}

// ------------------------------------------------------------------ node:path posix, the parts map.ts uses
fn is_dotdot(p: &[u8], a: usize, b: usize) -> bool {
    b - a == 2 && p[a] == b'.' && p[a + 1] == b'.'
}

/// A kept path segment `[lo, hi)`.
#[derive(Clone, Copy)]
pub struct Span {
    pub lo: usize,
    pub hi: usize,
}

/// normalizeString: the kept segments of `p`. '.' and empty segments drop; '..' pops the last kept segment unless
/// there is none or it is '..' itself, and then stays only when `above_root`.
fn norm_spans(p: &[u8], above_root: bool) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut i = 0;
    while i <= p.len() {
        let e = seg_end(p, false, i);
        if is_dotdot(p, i, e) {
            let k = spans.len();
            if k > 0 && !is_dotdot(p, spans[k - 1].lo, spans[k - 1].hi) {
                spans.truncate(k - 1);
            } else if above_root {
                spans.push(Span { lo: i, hi: e });
            }
        } else if e > i && !(e - i == 1 && p[i] == b'.') {
            spans.push(Span { lo: i, hi: e });
        }
        i = e + 1;
    }
    spans
}

/// The spans joined by '/', appended to out.
fn push_spans(mut out: String, p: &str, spans: &[Span]) -> String {
    let mut k = 0;
    while k < spans.len() {
        if k > 0 {
            out.push('/');
        }
        out.push_str(&p[spans[k].lo..spans[k].hi]);
        k += 1;
    }
    out
}

/// posix.resolve of an absolute path: '/' and the normalized segments, no trailing '/'.
pub fn resolve_abs(p: &str) -> String {
    let spans = norm_spans(p.as_bytes(), false);
    let out = String::from("/");
    push_spans(out, p, &spans)
}

/// posix.normalize.
pub fn normalize(p: &str) -> String {
    let b = p.as_bytes();
    if b.is_empty() {
        return String::from(".");
    }
    let abs = b[0] == b'/';
    let trailing = b[b.len() - 1] == b'/';
    let spans = norm_spans(b, !abs);
    if spans.is_empty() {
        if abs {
            return String::from("/");
        }
        return String::from(if trailing { "./" } else { "." });
    }
    let out = if abs { String::from("/") } else { String::new() };
    let mut out = push_spans(out, p, &spans);
    if trailing {
        out.push('/');
    }
    out
}

/// posix.join(to, part) for a non-empty `part`.
pub fn join(to: &str, part: &str) -> String {
    if to.is_empty() {
        return normalize(part);
    }
    let mut joined = String::from(to);
    joined.push('/');
    joined.push_str(part);
    normalize(&joined)
}

// ------------------------------------------------------------------ project-relocate/map.ts createPathMap (posix)
/// Where `path` moves when the project folder `from` moves to `to`; a path outside `from` stays as it is.
/// A `from` that is not absolute would resolve against process.cwd(); the port keeps the path (KD-1).
pub fn map_path(from: &str, to: &str, path: &str) -> String {
    let p = path.as_bytes();
    let f = from.as_bytes();
    if p.is_empty() || p[0] != b'/' || f.is_empty() || f[0] != b'/' {
        return String::from(path);
    }
    let rf = resolve_abs(from);
    let rp = resolve_abs(path);
    let (a, b) = (rf.as_bytes(), rp.as_bytes());
    if a == b {
        return String::from(to);
    }
    // withinKey: rp starts with rf + '/' (rf itself when it is the root).
    let start = if a.len() == 1 { 1 } else { a.len() + 1 };
    if b.len() < start || (a.len() > 1 && (&b[..a.len()] != a || b[a.len()] != b'/')) {
        return String::from(path);
    }
    // escapes(): a part starting "..\" counts as leaving the folder on posix too (accident kept, KD-2).
    if b.len() >= start + 3 && b[start] == b'.' && b[start + 1] == b'.' && b[start + 2] == b'\\' {
        return String::from(path);
    }
    join(to, &rp[start..])
}

// ------------------------------------------------------------------ process-id.ts text parts
/// Byte length of the JS whitespace (String.prototype.trim and regex \s) starting at `i`, None when there is none.
pub fn ws_width(s: &str, i: usize) -> Option<usize> {
    let b = s.as_bytes();
    let n = b.len();
    let c = b[i];
    if (9..=13).contains(&c) || c == 32 {
        return Some(1);
    }
    if c == 0xC2 && i + 1 < n && b[i + 1] == 0xA0 {
        return Some(2);
    }
    if i + 2 < n {
        let (d, e) = (b[i + 1], b[i + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && ((0x80..=0x8A).contains(&e) || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return Some(3);
        }
    }
    None
}

/// Byte length of the JS whitespace that ends at `j` (exclusive), None when there is none.
pub fn ws_before(s: &str, j: usize) -> Option<usize> {
    let mut k = 1;
    while k <= 3 && k <= j {
        if let Some(w) = ws_width(s, j - k) {
            if w == k {
                return Some(k);
            }
        }
        k += 1;
    }
    None
}

/// String.prototype.trim as a byte range.
pub fn trim_range(s: &str) -> Span {
    let mut lo = 0;
    while lo < s.len() {
        match ws_width(s, lo) {
            Some(w) => lo += w,
            None => break,
        }
    }
    let mut hi = s.len();
    while hi > lo {
        match ws_before(s, hi) {
            Some(w) => {
                if hi - lo < w {
                    hi = lo;
                } else {
                    hi -= w;
                }
            }
            None => break,
        }
    }
    Span { lo, hi }
}

/// Linux: field 22 of /proc/<pid>/stat, counted as field 19 after the ") " that ends the command name.
pub fn linux_start_id(stat: &str) -> Option<String> {
    let s = stat.as_bytes();
    let mut end = s.len();
    while end > 0 && s[end - 1] != b')' {
        end -= 1;
    }
    if end == 0 {
        return None;
    }
    // end is one past ')'; the TS slices from ')' + 2.
    let mut i = end + 1;
    let mut field = 0;
    while field < 19 {
        if i > s.len() {
            return None;
        }
        while i < s.len() && s[i] != b' ' {
            i += 1;
        }
        if i == s.len() {
            return None;
        }
        i += 1;
        field += 1;
    }
    if i > s.len() {
        return None;
    }
    let mut j = i;
    while j < s.len() && s[j] != b' ' {
        j += 1;
    }
    Some(String::from(&stat[i..j]))
}

/// Mac: the trimmed `ps -o lstart=` output, None when it is empty.
pub fn ps_start_id(out: &str) -> Option<String> {
    let r = trim_range(out);
    if r.lo == r.hi {
        return None;
    }
    Some(String::from(&out[r.lo..r.hi]))
}

pub const UNKNOWN_ID: &str = "미확보";

/// Linux: the trimmed boot_id text, UNKNOWN_ID when it is empty.
pub fn linux_boot_id(text: &str) -> String {
    let r = trim_range(text);
    if r.lo == r.hi {
        return String::from(UNKNOWN_ID);
    }
    String::from(&text[r.lo..r.hi])
}

/// The end of the JS whitespace run (regex \s*) that starts at `j0`.
fn skip_ws(s: &str, j0: usize) -> usize {
    let mut j = j0;
    while j < s.len() {
        match ws_width(s, j) {
            Some(w) => j += w,
            None => break,
        }
    }
    j
}

/// Mac: the digits of the leftmost /sec\s*=\s*(\d+)/ match in the sysctl output, UNKNOWN_ID when none matches.
pub fn darwin_boot_id(out: &str) -> String {
    let s = out.as_bytes();
    let mut i = 0;
    while i + 3 <= s.len() {
        if &s[i..i + 3] == b"sec" {
            let mut j = i + 3;
            j = skip_ws(out, j);
            if j < s.len() && s[j] == b'=' {
                j = skip_ws(out, j + 1);
                let d = j;
                while j < s.len() && s[j].is_ascii_digit() {
                    j += 1;
                }
                if j > d {
                    return String::from(&out[d..j]);
                }
            }
        }
        i += 1;
    }
    String::from(UNKNOWN_ID)
}
