// LMAP-CM hand Rust: Lair f5eacd9d src/backend/schedule-precheck.ts `PRECHECK_TIMEOUT_MS` (l8) and
// `redactCommandEcho` (l15-22), with the regex it uses, src/backend/automation/local-command.ts `SHELL_DIAGNOSTIC`
// (l27), written first. The regex is a hand byte matcher (`shell_diagnostic_line`); `\s` and `trim()` are the exact JS
// white space set in UTF-8 (`space_len`, as LMAP-AZ diagredact). Each `split('\n').filter(..).join('\n')` is one pass
// over line ranges into one builder; `split(needle).join('…')` is one left-to-right find loop into one builder. The
// trimmed command is a borrowed range. `needle.length` is counted in UTF-16 units from the UTF-8 bytes. The fns are in
// the same order as root.pruv.
#![allow(dead_code)]

extern "C" {
    fn memchr(s: *const u8, c: i32, n: usize) -> *const u8;
}

// The first index in a[lo..hi] holding byte c, or hi (C `memchr`, as Pruv `find_byte` emits it: R-6g5-3a).
fn find_byte(a: &[u8], c: u8, lo: usize, hi: usize) -> usize {
    if lo >= hi {
        return hi;
    }
    let s = &a[lo..hi];
    let p = unsafe { memchr(s.as_ptr(), c as i32, s.len()) };
    if p.is_null() { hi } else { lo + (p as usize - s.as_ptr() as usize) }
}

// ---------------------------------------------------------------- PRECHECK_TIMEOUT_MS (schedule-precheck.ts l8)
pub fn precheck_timeout_ms() -> i64 {
    return 60000;
}

// ---------------------------------------------------------------- JS white space (`\s`, `trim()`)
// The JS `\s` char starting at `k` (U+0009-000D, U+0020, U+00A0, U+1680, U+2000-200A, U+2028, U+2029, U+202F,
// U+205F, U+3000, U+FEFF): its UTF-8 length, 0 if none. (LMAP-AZ diagredact `space_len`.)
fn space_len(b: &[u8], k: usize) -> usize {
    let n = b.len();
    let c = b[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && k + 1 < n && b[k + 1] == 160 {
        return 2;
    }
    if k + 2 >= n {
        return 0;
    }
    let (c1, c2) = (b[k + 1], b[k + 2]);
    if c == 225 && c1 == 154 && c2 == 128 {
        return 3;
    }
    if c == 226 && c1 == 128 && (c2 <= 138 || c2 == 168 || c2 == 169 || c2 == 175) && c2 >= 128 {
        return 3;
    }
    if c == 226 && c1 == 129 && c2 == 159 {
        return 3;
    }
    if c == 227 && c1 == 128 && c2 == 128 {
        return 3;
    }
    if c == 239 && c1 == 187 && c2 == 191 {
        return 3;
    }
    0
}

// `\s*` from `k`, and the start of `trim()`: the end of the run of JS white space
fn skip_space(b: &[u8], k: usize) -> usize {
    let mut p = k;
    while p < b.len() {
        let s = space_len(b, p);
        if s == 0 {
            break;
        }
        p += s;
    }
    p
}

// The end of `trim()` for a text whose start is `a`: just past the last char that is not white space (`a` if none)
fn trim_end(b: &[u8], a: usize) -> usize {
    let n = b.len();
    let mut p = a;
    let mut end = a;
    while p < n {
        let s = space_len(b, p);
        if s > 0 {
            p += s;
        } else {
            let mut q = p + 1;
            while q < n && b[q] >= 128 && b[q] < 192 {
                q += 1;
            }
            p = q;
            end = q;
        }
    }
    end
}

// ---------------------------------------------------------------- SHELL_DIAGNOSTIC (local-command.ts l27)
// `(?:ba|z|da|k|mk|fi|tc|c)?sh` at `p`: the index after `sh`, or -1. The prefixes never start with `s`, so at most
// one way matches.
fn shell_name_end(b: &[u8], p: usize) -> i64 {
    let n = b.len();
    let mut q = p;
    if q + 1 < n {
        let (c, d) = (b[q], b[q + 1]);
        if (c == b'b' && d == b'a') || (c == b'd' && d == b'a') || (c == b'm' && d == b'k') || (c == b'f' && d == b'i')
            || (c == b't' && d == b'c') {
            q += 2;
        } else if c == b'z' || c == b'k' || c == b'c' {
            q += 1;
        }
    }
    if q + 1 < n && b[q] == b's' && b[q + 1] == b'h' {
        return (q + 2) as i64;
    }
    -1
}

// `(?:\[\d+\])?:` at `q` (`\d` is ASCII)
fn colon_tail(b: &[u8], q: usize) -> bool {
    let n = b.len();
    if q < n && b[q] == b'[' {
        let mut r = q + 1;
        while r < n && b[r] >= b'0' && b[r] <= b'9' {
            r += 1;
        }
        return r > q + 1 && r + 1 < n && b[r] == b']' && b[r + 1] == b':';
    }
    q < n && b[q] == b':'
}

// SHELL_DIAGNOSTIC.test(line):
// ^\s*(?:-?(?:/[^\s:]*/)?(?:ba|z|da|k|mk|fi|tc|c)?sh|\(eval\))(?:\[\d+\])?:
// After `\s*` the next char is never white space, so the run is taken whole; `-?` is taken when present (nothing
// else can start with `-`). The path group `/[^\s:]*/` may end at any `/` of the `[^\s:]` run after the first `/`:
// each one is tried (the run holds no `:`, so the tails do not overlap much: linear).
pub fn shell_diagnostic_line(line: &str) -> bool {
    let b = line.as_bytes();
    let n = b.len();
    let mut p = skip_space(b, 0);
    if p < n && b[p] == b'(' {
        return p + 6 <= n && &b[p..p + 6] == b"(eval)" && colon_tail(b, p + 6);
    }
    if p < n && b[p] == b'-' {
        p += 1;
    }
    let e = shell_name_end(b, p);
    if e >= 0 && colon_tail(b, e as usize) {
        return true;
    }
    if p < n && b[p] == b'/' {
        let mut q = p + 1;
        while q < n {
            if b[q] == b':' || space_len(b, q) > 0 {
                break;
            }
            if b[q] == b'/' {
                let e = shell_name_end(b, q + 1);
                if e >= 0 && colon_tail(b, e as usize) {
                    return true;
                }
            }
            q += 1;
        }
    }
    false
}

// text.split('\n').filter(line => !SHELL_DIAGNOSTIC.test(line)).join('\n'): one pass over the line ranges
fn drop_diagnostic_lines(text: &str) -> String {
    let b = text.as_bytes();
    let n = b.len();
    let mut out = String::new();
    let mut first = true;
    let mut ls = 0;
    while ls <= n {
        let le = find_byte(b, b'\n', ls, n);
        if !shell_diagnostic_line(&text[ls..le]) {
            if !first {
                out.push('\n');
            }
            out.push_str(&text[ls..le]);
            first = false;
        }
        ls = le + 1;
    }
    out
}

// ---------------------------------------------------------------- redactCommandEcho (schedule-precheck.ts l15-22)
// `s.length` in UTF-16 units, from the UTF-8 bytes: one per lead byte, one more per 4-byte lead
fn utf16_units(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut u = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c < 128 || c >= 192 {
            u += 1;
        }
        if c >= 240 {
            u += 1;
        }
        i += 1;
    }
    u
}

// The first index in h[lo..hi] where `nd` starts (all of it inside), or -1: memchr on the first byte, then a byte
// compare. `nd` is not empty. The two char boundary checks always hold for valid UTF-8 (`nd` is whole chars); root.pruv
// has them so its verifier knows the match can be cut out, and they are kept here too.
fn find_in(h: &[u8], lo: usize, hi: usize, nd: &[u8]) -> i64 {
    // `is_char_boundary` on bytes (Pruv R-6b-5)
    let boundary = |h: &[u8], i: usize| i == 0 || i == h.len() || h[i] < 128 || h[i] >= 192;
    let m = nd.len();
    if lo + m > hi {
        return -1;
    }
    let last = hi - m;
    let mut i = find_byte(h, nd[0], lo, last + 1);
    while i <= last {
        if &h[i..i + m] == nd && boundary(h, i) && boundary(h, i + m) {
            return i as i64;
        }
        i = find_byte(h, nd[0], i + 1, last + 1);
    }
    -1
}

// text.split(needle).join('…'), `first` the first match: non-overlapping, left to right, one builder
fn replace_all(h: &str, nd: &str, first: usize) -> String {
    let (b, m) = (h.as_bytes(), nd.len());
    let mut out = String::new();
    let mut run = 0;
    let mut i = first as i64;
    while i >= 0 {
        let k = i as usize;
        out.push_str(&h[run..k]);
        out.push_str("…");
        run = k + m;
        i = find_in(b, run, b.len(), nd.as_bytes());
    }
    out.push_str(&h[run..]);
    out
}

// text.split('\n').filter(line => !line.includes(needle)).join('\n'): one pass over the line ranges
fn drop_lines_with(h: &str, nd: &str) -> String {
    let b = h.as_bytes();
    let n = b.len();
    let mut out = String::new();
    let mut first = true;
    let mut ls = 0;
    while ls <= n {
        let le = find_byte(b, b'\n', ls, n);
        if find_in(b, ls, le, nd.as_bytes()) < 0 {
            if !first {
                out.push('\n');
            }
            out.push_str(&h[ls..le]);
            first = false;
        }
        ls = le + 1;
    }
    out
}

// the part after the diagnostic filter, `needle` not empty: not found -> the text as is; under 12 UTF-16 units ->
// replace; else drop the lines that hold it
fn redact_needle(kept: String, nd: &str) -> String {
    let first = find_in(kept.as_bytes(), 0, kept.len(), nd.as_bytes());
    if first < 0 {
        return kept;
    }
    if utf16_units(nd) < 12 {
        return replace_all(&kept, nd, first as usize);
    }
    return drop_lines_with(&kept, nd);
}

pub fn redact_command_echo(text: &str, command: &str) -> String {
    let kept = drop_diagnostic_lines(text);
    let c = command.as_bytes();
    let a = skip_space(c, 0);
    let e = trim_end(c, a);
    if a == e {
        return kept;
    }
    return redact_needle(kept, &command[a..e]);
}
