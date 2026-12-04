// LMAP-AT hand Rust (written first): Lair b90b6c53 src/backend/git-history.ts, the sync parsers: the constants
// FILES_MAX / OUTPUT_LIMIT / OID / FS / RS (as fns), firstLine, checkedPath / checkedOid (as bool drivers: throw is
// false), parseRefs, records, configKey, trackCounts, parseNameStatus and unquote. Text is UTF-8 (`&str`); `===` on
// strings is byte equality; `.length` counts UTF-16 units by hand. `trim()` is ASCII (KD-1), `toLowerCase()` is ASCII
// (KD-2), the 300-unit cut stops before a pair (KD-3), counts saturate at 2^53 (KD-4). README.md has the rows.
#![allow(dead_code)]

// ---------------------------------------------------------------- constants (git-history.ts:10-18)
// `const FILES_MAX = 2000`
pub fn files_max() -> i64 { 2000 }

// `const OUTPUT_LIMIT = 4 * 1024 * 1024`
pub fn output_limit() -> i64 { 4194304 }

// `const OID = /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/` as a matcher (`$` without `m` is the end of the text).
pub fn is_oid(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 40 && b.len() != 64 {
        return false;
    }
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if !((c >= b'0' && c <= b'9') || (c >= b'a' && c <= b'f')) {
            return false;
        }
        k += 1;
    }
    true
}

// `const FS = '\x1f'` (the one UTF-16 unit, as its code)
pub fn fs() -> i64 { 31 }

// `const RS = '\x1e'`
pub fn rs() -> i64 { 30 }

// `CommitFile['kind']` codes
fn kind_modified() -> i64 { 0 }
fn kind_added() -> i64 { 1 }
fn kind_deleted() -> i64 { 2 }
fn kind_renamed() -> i64 { 3 }

// `HistoryRef['kind']` codes
fn ref_branch() -> i64 { 0 }
fn ref_head() -> i64 { 1 }
fn ref_tag() -> i64 { 2 }
fn ref_remote() -> i64 { 3 }

// JS `Number` of a digit run past 2^53 is not exact (KD-4): the count saturates here.
pub const COUNT_CAP: i64 = 9007199254740992;

// `firstLine` keeps at most 300 UTF-16 units.
pub const LINE_UNITS: i64 = 300;

// `checkedPath` takes at most 4096 UTF-16 units.
pub const PATH_UNITS: i64 = 4096;

pub struct HistoryRef {
    pub name: String,
    pub kind: i64,
    pub head: bool,
}

// `CommitFile` without the fields parseNameStatus never sets
pub struct CommitFile {
    pub path: String,
    pub old_path: Option<String>,
    pub kind: i64,
}

// ---------------------------------------------------------------- text helpers
// `trim()` by ASCII (KD-1).
fn is_space(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

// `t[at..hi]` starts with `p`.
fn has_at(t: &str, at: usize, hi: usize, p: &str) -> bool {
    at + p.len() <= hi && &t.as_bytes()[at..at + p.len()] == p.as_bytes()
}

// The first `c` in `s[a..b]`, or `b`.
fn find_from(s: &str, a: usize, b: usize, c: u8) -> usize {
    let t = s.as_bytes();
    let mut k = a;
    while k < b && t[k] != c {
        k += 1;
    }
    k
}

fn trim_lo(s: &str, a: usize, b: usize) -> usize {
    let t = s.as_bytes();
    let mut lo = a;
    while lo < b && is_space(t[lo]) {
        lo += 1;
    }
    lo
}

fn trim_hi(s: &str, lo: usize, b: usize) -> usize {
    let t = s.as_bytes();
    let mut hi = b;
    while hi > lo && is_space(t[hi - 1]) {
        hi -= 1;
    }
    hi
}

// s[lo..hi]; every cut is next to an ASCII byte or at the ends, so the check is never false on a str.
fn copy_span(s: &str, lo: usize, hi: usize) -> String {
    if s.is_char_boundary(lo) && s.is_char_boundary(hi) {
        return s[lo..hi].to_string();
    }
    String::new()
}

// A String field as a new String.
fn copy_text(s: &str) -> String {
    s.to_string()
}

// UTF-16 units of the char whose UTF-8 byte is `c`: 2 for a 4-byte lead, 1 for ASCII or a lead, 0 for a continuation.
fn units_of(c: u8) -> i64 {
    if c >= 0xF0 {
        return 2;
    }
    if c < 0x80 || c >= 0xC0 {
        return 1;
    }
    0
}

// `.length` of s (UTF-16 units).
fn utf16_len(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut units: i64 = 0;
    let mut k = 0;
    while k < b.len() {
        units += units_of(b[k]);
        k += 1;
    }
    units
}

// ---------------------------------------------------------------- firstLine (git-history.ts:38)
// The end of the longest prefix of s[lo..hi] with at most `max` UTF-16 units that does not end inside a pair (KD-3).
fn unit_cut(s: &str, lo: usize, hi: usize, max: i64) -> usize {
    let t = s.as_bytes();
    let mut units: i64 = 0;
    let mut k = lo;
    while k < hi {
        let u = units_of(t[k]);
        if units + u > max {
            break;
        }
        units += u;
        k += 1;
    }
    k
}

// `(text.split('\n').find(line => line.trim()) ?? '').trim().slice(0, 300)`
pub fn first_line(text: &str) -> String {
    let n = text.len();
    let mut a = 0;
    loop {
        let e = find_from(text, a, n, b'\n');
        let lo = trim_lo(text, a, e);
        let hi = trim_hi(text, lo, e);
        if lo < hi {
            return copy_span(text, lo, unit_cut(text, lo, hi, LINE_UNITS));
        }
        if e == n {
            break;
        }
        a = e + 1;
    }
    String::new()
}

// ---------------------------------------------------------------- checkedPath / checkedOid (git-history.ts:41, 47)
fn is_alpha(c: u8) -> bool {
    (c >= b'A' && c <= b'Z') || (c >= b'a' && c <= b'z')
}

// `value.split('/').some(part => part === '' || part === '.' || part === '..')`
fn has_bad_part(value: &str) -> bool {
    let t = value.as_bytes();
    let n = value.len();
    let mut a = 0;
    loop {
        let e = find_from(value, a, n, b'/');
        let w = e - a;
        if w == 0 || (w == 1 && t[a] == b'.') || (w == 2 && t[a] == b'.' && t[a + 1] == b'.') {
            return true;
        }
        if e == n {
            break;
        }
        a = e + 1;
    }
    false
}

// checkedPath(value) returns (true) or throws (false).
pub fn checked_path(value: &str) -> bool {
    let t = value.as_bytes();
    let n = value.len();
    if n == 0 || utf16_len(value) > PATH_UNITS {
        return false;
    }
    if find_from(value, 0, n, 0) < n || find_from(value, 0, n, b'\\') < n || t[0] == b'/' {
        return false;
    }
    if n >= 2 && is_alpha(t[0]) && t[1] == b':' {
        return false;
    }
    !has_bad_part(value)
}

// checkedOid(value) returns (true) or throws (false); a `str` entry is always `typeof value === 'string'`.
pub fn checked_oid(value: &str) -> bool {
    is_oid(value)
}

// ---------------------------------------------------------------- parseRefs (git-history.ts:73)
// A line terminator at s[k] (LF, CR, U+2028, U+2029): what `.` does not match.
fn is_terminator_at(s: &str, k: usize, hi: usize) -> bool {
    let t = s.as_bytes();
    t[k] == 10 || t[k] == 13 || (t[k] == 0xE2 && k + 2 < hi && t[k + 1] == 0x80 && (t[k + 2] == 0xA8 || t[k + 2] == 0xA9))
}

// `/^HEAD -> (refs\/heads\/.+)$/` on s[lo..hi]: the prefix, then one or more chars that are not line terminators.
fn is_arrow(s: &str, lo: usize, hi: usize) -> bool {
    if !has_at(s, lo, hi, "HEAD -> refs/heads/") || lo + 19 >= hi {
        return false;
    }
    let mut k = lo + 19;
    while k < hi {
        if is_terminator_at(s, k, hi) {
            return false;
        }
        k += 1;
    }
    true
}

fn new_ref(s: &str, lo: usize, hi: usize, kind: i64, head: bool) -> HistoryRef {
    HistoryRef { name: copy_span(s, lo, hi), kind, head }
}

// One `raw.trim()` token s[lo..hi] (not empty); pushes at most one ref.
fn push_ref(mut refs: Vec<HistoryRef>, s: &str, lo: usize, hi: usize) -> Vec<HistoryRef> {
    if is_arrow(s, lo, hi) {
        refs.push(new_ref(s, lo + 19, hi, ref_branch(), true));
        return refs;
    }
    if hi - lo == 4 && has_at(s, lo, hi, "HEAD") {
        refs.push(new_ref(s, lo, hi, ref_head(), true));
        return refs;
    }
    if has_at(s, lo, hi, "tag: refs/tags/") {
        refs.push(new_ref(s, lo + 15, hi, ref_tag(), false));
    } else if has_at(s, lo, hi, "refs/heads/") {
        refs.push(new_ref(s, lo + 11, hi, ref_branch(), false));
    } else if has_at(s, lo, hi, "refs/remotes/") && !(hi - lo >= 5 && has_at(s, hi - 5, hi, "/HEAD")) {
        refs.push(new_ref(s, lo + 13, hi, ref_remote(), false));
    }
    refs
}

// The first `, ` in s[a..], or len(s).
fn find_sep(s: &str, a: usize) -> usize {
    let t = s.as_bytes();
    let n = s.len();
    let mut k = a;
    while k + 1 < n && !(t[k] == b',' && t[k + 1] == b' ') {
        k += 1;
    }
    if k + 1 < n {
        return k;
    }
    n
}

fn parse_refs(decoration: &str) -> Vec<HistoryRef> {
    let n = decoration.len();
    let mut refs: Vec<HistoryRef> = Vec::new();
    let mut a = 0;
    loop {
        let e = find_sep(decoration, a);
        let lo = trim_lo(decoration, a, e);
        let hi = trim_hi(decoration, lo, e);
        if lo < hi {
            refs = push_ref(refs, decoration, lo, hi);
        }
        if e == n {
            break;
        }
        a = e + 2;
    }
    refs
}

// `HistoryRef[]` per field (LMAPAH-G1: a record with a String field is no entry result)
pub fn parse_refs_names(decoration: &str) -> Vec<String> {
    let r = parse_refs(decoration);
    let mut out: Vec<String> = Vec::with_capacity(r.len());
    let mut k = 0;
    while k < r.len() {
        out.push(copy_text(&r[k].name));
        k += 1;
    }
    out
}

pub fn parse_refs_kinds(decoration: &str) -> Vec<i64> {
    let r = parse_refs(decoration);
    let mut out: Vec<i64> = Vec::with_capacity(r.len());
    let mut k = 0;
    while k < r.len() {
        out.push(r[k].kind);
        k += 1;
    }
    out
}

// `head: true` or no `head` field (false)
pub fn parse_refs_head(decoration: &str) -> Vec<bool> {
    let r = parse_refs(decoration);
    let mut out: Vec<bool> = Vec::with_capacity(r.len());
    let mut k = 0;
    while k < r.len() {
        out.push(r[k].head);
        k += 1;
    }
    out
}

// ---------------------------------------------------------------- records (git-history.ts:89)
// `out.split(RS)`, the last piece dropped, `/^\n+/` cut from each.
pub fn records(out: &str) -> Vec<String> {
    let t = out.as_bytes();
    let n = out.len();
    let mut pieces: Vec<String> = Vec::new();
    let mut a = 0;
    loop {
        let e = find_from(out, a, n, 30);
        if e == n {
            break;
        }
        let mut lo = a;
        while lo < e && t[lo] == b'\n' {
            lo += 1;
        }
        pieces.push(copy_span(out, lo, e));
        a = e + 1;
    }
    pieces
}

// ---------------------------------------------------------------- configKey (git-history.ts:173)
// `out + s[lo..hi].toLowerCase()` with ASCII case (KD-2): runs without A-Z are pushed as is.
fn push_lower(mut out: String, s: &str, lo: usize, hi: usize) -> String {
    let t = s.as_bytes();
    let mut a = lo;
    let mut k = lo;
    while k < hi {
        if t[k] >= b'A' && t[k] <= b'Z' {
            out.push_str(&s[a..k]);
            out.push((t[k] + 32) as char);
            a = k + 1;
        }
        k += 1;
    }
    out.push_str(&s[a..hi]);
    out
}

// The last `.` in s, or len(s).
fn find_last_dot(s: &str) -> usize {
    let t = s.as_bytes();
    let mut k = s.len();
    while k > 0 {
        if t[k - 1] == b'.' {
            return k - 1;
        }
        k -= 1;
    }
    s.len()
}

pub fn config_key(key: &str) -> String {
    let n = key.len();
    let first = find_from(key, 0, n, b'.');
    let last = find_last_dot(key);
    let out = String::with_capacity(n);
    if first == n || first == last {
        return push_lower(out, key, 0, n);
    }
    let mut out = push_lower(out, key, 0, first);
    out.push_str(&key[first..last]);
    out.push('.');
    push_lower(out, key, last + 1, n)
}

// ---------------------------------------------------------------- trackCounts (git-history.ts:355)
// `Number(new RegExp(word + '(\\d+)').exec(track)?.[1] ?? 0)`: the first `word` with a digit after it; the digits,
// saturated at 2^53 (KD-4).
fn track_count(track: &str, word: &str) -> i64 {
    let t = track.as_bytes();
    let n = track.len();
    let mut k = 0;
    while k + word.len() < n {
        let d = k + word.len();
        if has_at(track, k, n, word) && t[d] >= b'0' && t[d] <= b'9' {
            let mut v: i64 = 0;
            let mut q = d;
            while q < n && t[q] >= b'0' && t[q] <= b'9' {
                if v < COUNT_CAP {
                    v = v * 10 + (t[q] - b'0') as i64;
                    if v > COUNT_CAP {
                        v = COUNT_CAP;
                    }
                }
                q += 1;
            }
            return v;
        }
        k += 1;
    }
    0
}

// `trackCounts(track)` per field
pub fn track_ahead(track: &str) -> i64 {
    track_count(track, "ahead ")
}

pub fn track_behind(track: &str) -> i64 {
    track_count(track, "behind ")
}

// ---------------------------------------------------------------- parseNameStatus (git-history.ts:493)
// The tokens of `out.split('\0')` with a last empty token popped: a token starts at `a` exactly when `a < len(out)`.
fn parse_name_status(out: &str, cut: bool) -> Vec<CommitFile> {
    let t = out.as_bytes();
    let n = out.len();
    let mut files: Vec<CommitFile> = Vec::new();
    let mut a = 0;
    while a < n {
        let e = find_from(out, a, n, 0);
        let code: i64 = if e > a { t[a] as i64 } else { -1 };
        a = e + 1;
        if code == b'R' as i64 || code == b'C' as i64 {
            if a >= n {
                break;
            }
            let fe = find_from(out, a, n, 0);
            let from = a;
            a = fe + 1;
            if a >= n {
                break;
            }
            let te = find_from(out, a, n, 0);
            let to = a;
            a = te + 1;
            if code == b'R' as i64 {
                files.push(CommitFile { path: copy_span(out, to, te), old_path: Some(copy_span(out, from, fe)), kind: kind_renamed() });
            } else {
                files.push(CommitFile { path: copy_span(out, to, te), old_path: None, kind: kind_added() });
            }
        } else {
            if a >= n {
                break;
            }
            let pe = find_from(out, a, n, 0);
            let path = a;
            a = pe + 1;
            let kind = if code == b'A' as i64 { kind_added() } else if code == b'D' as i64 { kind_deleted() } else { kind_modified() };
            files.push(CommitFile { path: copy_span(out, path, pe), old_path: None, kind });
        }
    }
    if cut && !files.is_empty() {
        let keep = files.len() - 1;
        files.truncate(keep);
    }
    files
}

fn has_old(f: &CommitFile) -> bool {
    match &f.old_path {
        Some(_) => true,
        None => false,
    }
}

// `oldPath ?? ''`
fn old_text(f: &CommitFile) -> String {
    match &f.old_path {
        Some(o) => copy_text(o),
        None => String::new(),
    }
}

// `CommitFile[]` per field (LMAPAH-G1)
pub fn parse_name_status_paths(out: &str, cut: bool) -> Vec<String> {
    let f = parse_name_status(out, cut);
    let mut r: Vec<String> = Vec::with_capacity(f.len());
    let mut k = 0;
    while k < f.len() {
        r.push(copy_text(&f[k].path));
        k += 1;
    }
    r
}

// `oldPath ?? ''` (`has_old` tells the two apart)
pub fn parse_name_status_old_paths(out: &str, cut: bool) -> Vec<String> {
    let f = parse_name_status(out, cut);
    let mut r: Vec<String> = Vec::with_capacity(f.len());
    let mut k = 0;
    while k < f.len() {
        r.push(old_text(&f[k]));
        k += 1;
    }
    r
}

pub fn parse_name_status_has_old(out: &str, cut: bool) -> Vec<bool> {
    let f = parse_name_status(out, cut);
    let mut r: Vec<bool> = Vec::with_capacity(f.len());
    let mut k = 0;
    while k < f.len() {
        r.push(has_old(&f[k]));
        k += 1;
    }
    r
}

pub fn parse_name_status_kinds(out: &str, cut: bool) -> Vec<i64> {
    let f = parse_name_status(out, cut);
    let mut r: Vec<i64> = Vec::with_capacity(f.len());
    let mut k = 0;
    while k < f.len() {
        r.push(f[k].kind);
        k += 1;
    }
    r
}

// ---------------------------------------------------------------- unquote (git-history.ts:595)
// The byte of a simple escape `\x` (`t n r a b f v " \`), or -1.
fn simple_escape(c: u8) -> i64 {
    match c {
        b't' => 9,
        b'n' => 10,
        b'r' => 13,
        b'a' => 7,
        b'b' => 8,
        b'f' => 12,
        b'v' => 11,
        b'"' => 34,
        b'\\' => 92,
        _ => -1,
    }
}

fn is_octal(c: u8, top: u8) -> bool {
    c >= b'0' && c <= top
}

// `Buffer.from(bytes).toString('utf8')`: lossy UTF-8 (U+FFFD per maximal subpart). Pruv has no lossy decode
// (LMAPAT-G1): the port returns None for invalid bytes, the hand the lossy text.
fn text_of(b: &[u8]) -> Option<String> {
    Some(String::from_utf8_lossy(b).into_owned())
}

pub fn unquote(value: &str) -> Option<String> {
    let t = value.as_bytes();
    let n = value.len();
    if n == 0 || t[0] != b'"' || t[n - 1] != b'"' {
        return Some(value.to_string());
    }
    if n == 1 {
        return Some(String::new());
    }
    let hi = n - 1;
    let mut buf: Vec<u8> = vec![0; hi - 1];
    let mut o = 0;
    let mut i = 1;
    while i < hi {
        let c = t[i];
        if c != b'\\' {
            buf[o] = c;
            o += 1;
            i += 1;
            continue;
        }
        let next = if i + 1 < hi { simple_escape(t[i + 1]) } else { -1 };
        if next >= 0 {
            buf[o] = next as u8;
            o += 1;
            i += 2;
            continue;
        }
        if i + 3 < hi && is_octal(t[i + 1], b'3') && is_octal(t[i + 2], b'7') && is_octal(t[i + 3], b'7') {
            buf[o] = ((t[i + 1] - b'0') * 64 + (t[i + 2] - b'0') * 8 + (t[i + 3] - b'0')) as u8;
            o += 1;
            i += 4;
            continue;
        }
        buf[o] = c;
        o += 1;
        i += 1;
    }
    text_of(&buf[0..o])
}
