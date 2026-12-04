// LMAP-EG hand Rust: Lair src/backend/reply-paths.ts (654d6c67), the decision half, written first. Strings are UTF-8
// `&str` read as bytes; every set the TS tests is ASCII. fs / path / homedir / decodeURI / fileURLToPath stay with the
// host, which passes their answers in (README).
#![allow(dead_code)]
use std::collections::HashSet;

pub fn max_value_units() -> i64 { 4096 }
pub fn walk_budget() -> i64 { 20000 }
pub fn max_depth() -> i64 { 6 }

fn is_alnum(b: u8) -> bool { b.is_ascii_alphanumeric() }

fn is_sep(b: u8) -> bool { b == b'/' || b == b'\\' }

/// `/[A-Za-z0-9.~\-/\\%:]/` on the char before a match.
fn before_blocks(b: u8) -> bool {
    is_alnum(b) || b == b'.' || b == b'~' || b == b'-' || b == b'/' || b == b'\\' || b == b'%' || b == b':'
}

/// `/[A-Za-z0-9\-/\\%]/` on the char after a match.
fn after_blocks(b: u8) -> bool {
    is_alnum(b) || b == b'-' || b == b'/' || b == b'\\' || b == b'%'
}

/// `form` sits in `text` at `at`.
fn match_at(t: &[u8], f: &[u8], at: usize) -> bool {
    t[at..at + f.len()] == *f
}

/// appearsAsPath (14): `form` appears in `text` with no path char glued on either side.
pub fn appears_as_path(text: &str, form: &str) -> bool {
    let t = text.as_bytes();
    let f = form.as_bytes();
    if f.len() > t.len() {
        return false;
    }
    let last = t.len() - f.len();
    let mut at = 0;
    while at <= last {
        if match_at(t, f, at) {
            let end = at + f.len();
            let blocked_before = at > 0 && before_blocks(t[at - 1]);
            let blocked_after = end < t.len()
                && (after_blocks(t[end]) || (t[end] == b'.' && end + 1 < t.len() && is_alnum(t[end + 1])));
            if !blocked_before && !blocked_after {
                return true;
            }
        }
        at += 1;
    }
    false
}

/// NETWORK_PATH = /^[\\/]{2}/
pub fn is_network_path(v: &str) -> bool {
    let b = v.as_bytes();
    b.len() >= 2 && is_sep(b[0]) && is_sep(b[1])
}

/// node:path isAbsolute: posix `/x`; win32 a leading separator or `X:` + separator.
fn is_absolute(v: &str, windows: bool) -> bool {
    let b = v.as_bytes();
    if b.is_empty() {
        return false;
    }
    if !windows {
        return b[0] == b'/';
    }
    if is_sep(b[0]) {
        return true;
    }
    b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && is_sep(b[2])
}

/// Byte `b` equals the lower-case byte `c` ignoring ASCII case.
fn fold_eq(b: u8, c: u8) -> bool {
    b == c || (b.is_ascii_uppercase() && b + 32 == c)
}

/// ASCII case-insensitive prefix test of `v` at `at` against lower-case `lit`.
fn has_prefix_fold(v: &[u8], at: usize, lit: &[u8]) -> bool {
    if v.len() < at + lit.len() {
        return false;
    }
    let mut i = 0;
    while i < lit.len() {
        if !fold_eq(v[at + i], lit[i]) {
            return false;
        }
        i += 1;
    }
    true
}

/// Kind of the literal path (pathInTexts 123): 1 local file URL, 2 remote file URL (refused), 3 home `~/`,
/// 4 network (refused), 5 absolute, 6 relative. platform 0 = win32, else posix.
pub fn path_kind(v: &str, platform: i64) -> i64 {
    let b = v.as_bytes();
    if has_prefix_fold(b, 0, b"file://") {
        if has_prefix_fold(b, 7, b"/") || has_prefix_fold(b, 7, b"localhost/") {
            return 1;
        }
        return 2;
    }
    if b.len() >= 2 && b[0] == b'~' && is_sep(b[1]) {
        return 3;
    }
    if is_network_path(v) {
        return 4;
    }
    if is_absolute(v, platform == 0) {
        return 5;
    }
    6
}

/// `value && value.length <= 4096 && !value.includes('\0')`, the length in UTF-16 units counted from UTF-8 bytes.
pub fn path_value_ok(v: &str) -> bool {
    let b = v.as_bytes();
    if b.is_empty() {
        return false;
    }
    let mut units: i64 = 0;
    let mut i = 0;
    while i < b.len() {
        let x = b[i];
        if x == 0 {
            return false;
        }
        if x < 0x80 || (0xC0..0xF0).contains(&x) {
            units += 1;
        } else if x >= 0xF0 {
            units += 2;
        }
        if units > 4096 {
            return false;
        }
        i += 1;
    }
    true
}

/// encodeURI keeps A-Z a-z 0-9 and `;,/?:@&=+$-_.!~*'()#`.
fn uri_keep(b: u8) -> bool {
    is_alnum(b) || b == b';' || b == b',' || b == b'/' || b == b'?' || b == b':' || b == b'@' || b == b'&'
        || b == b'=' || b == b'+' || b == b'$' || b == b'-' || b == b'_' || b == b'.' || b == b'!' || b == b'~'
        || b == b'*' || b == b'\'' || b == b'(' || b == b')' || b == b'#'
}

fn hex_digit(n: u8) -> char {
    if n < 10 { (b'0' + n) as char } else { (b'A' + n - 10) as char }
}

/// encodeURI over UTF-8 bytes (upper-case hex).
pub fn encode_uri(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = String::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let x = b[i];
        if uri_keep(x) {
            out.push(x as char);
        } else {
            out.push('%');
            out.push(hex_digit(x >> 4));
            out.push(hex_digit(x & 15));
        }
        i += 1;
    }
    out
}

/// `texts.find(text => forms.some(form => appearsAsPath(text, form)))` over the forms value / decoded / encodeURI(value):
/// the index of the first text, -1 when none.
pub fn find_text(texts: &[String], value: &str, decoded: &str) -> i64 {
    let encoded = encode_uri(value);
    let mut i = 0;
    while i < texts.len() {
        let t = texts[i].as_str();
        if appears_as_path(t, value) || appears_as_path(t, decoded) || appears_as_path(t, &encoded) {
            return i as i64;
        }
        i += 1;
    }
    -1
}

/// The literal pick: true = the value as sent, false = the decoded form.
pub fn literal_is_value(found: &str, value: &str) -> bool {
    if appears_as_path(found, value) {
        return true;
    }
    let encoded = encode_uri(value);
    appears_as_path(found, &encoded)
}

/// Ordered dedup of `roots` without `project` (`new Set` + `delete(project)`); with `lead`, `project` comes first
/// (`new Set([project, ...list])`).
fn dedup_roots(roots: &[String], project: &str, lead: bool) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<String> = Vec::with_capacity(roots.len() + 1);
    if lead {
        out.push(project.to_string());
    }
    let mut i = 0;
    while i < roots.len() {
        let r = roots[i].as_str();
        if r != project && seen.insert(r) {
            out.push(r.to_string());
        }
        i += 1;
    }
    out
}

/// replyPathRoots (50): the candidate roots in order, each once, without the project.
pub fn reply_path_roots(roots: &[String], project: &str) -> Vec<String> {
    dedup_roots(roots, project, false)
}

/// The suffix walk roots: the project, then the roots in order, each once.
pub fn walk_roots(roots: &[String], project: &str) -> Vec<String> {
    dedup_roots(roots, project, true)
}

/// outsideRel: the first `/` or `\` part is `..`, or the rel is absolute.
pub fn outside_rel(rel: &str, platform: i64) -> bool {
    let b = rel.as_bytes();
    let mut e = 0;
    while e < b.len() && !is_sep(b[e]) {
        e += 1;
    }
    (e == 2 && b[0] == b'.' && b[1] == b'.') || is_absolute(rel, platform == 0)
}

/// `rel.split(/[\\/]/).filter(Boolean)`.
pub fn rel_parts(rel: &str) -> Vec<String> {
    let b = rel.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let mut e = i;
        while e < b.len() && !is_sep(b[e]) {
            e += 1;
        }
        if e > i {
            out.push(rel[i..e].to_string());
        }
        i = e + 1;
    }
    out
}

/// SKIP_DIRS.
pub fn skip_dir(name: &str) -> bool {
    name == "node_modules" || name == ".git" || name == "target" || name == "dist" || name == "build" || name == ".cache"
}

/// walk(dir, depth) head: go into a folder only at depth <= 6 with budget left.
pub fn walk_enter(depth: i64, left: i64) -> bool {
    depth <= 6 && left > 0
}

/// One folder entry, `left` already decremented: 0 stop, 1 descend, 2 skip, 3 candidate (scored).
pub fn entry_code(left: i64, is_dir: bool, is_file: bool, name: &str, wanted: &str) -> i64 {
    if left <= 0 {
        return 0;
    }
    if is_dir {
        if skip_dir(name) {
            return 2;
        }
        return 1;
    }
    if !is_file || name != wanted {
        return 2;
    }
    3
}

/// How many trailing `/` or `\` parts of `full` equal the trailing parts of `wanted`.
pub fn suffix_score(full: &str, wanted: &[String]) -> i64 {
    let b = full.as_bytes();
    let mut score: usize = 0;
    let mut end = b.len();
    while score < wanted.len() {
        let mut a = end;
        while a > 0 && !is_sep(b[a - 1]) {
            a -= 1;
        }
        if full[a..end] != *wanted[wanted.len() - 1 - score] {
            return score as i64;
        }
        score += 1;
        if a == 0 {
            return score as i64;
        }
        end = a - 1;
    }
    score as i64
}

/// The best candidate update: 0 keep, 1 replace (score above, or no best yet), 2 tie (same score, other path).
pub fn best_code(score: i64, has_best: bool, best_score: i64, full: &str, best: &str) -> i64 {
    if !has_best || score > best_score {
        return 1;
    }
    if score == best_score && full != best {
        return 2;
    }
    0
}

/// replyPathElsewhere (102) head: 0 the path exists, 1 the rel is empty or outside the project (both: keep abs),
/// 2 go on (same rel under the roots, then the suffix walk).
pub fn elsewhere_code(present: bool, rel: &str, platform: i64) -> i64 {
    if present {
        return 0;
    }
    if rel.is_empty() || outside_rel(rel, platform) {
        return 1;
    }
    2
}

/// replyPathElsewhere tail after the walk: 1 take the best path, 0 keep abs (budget ran out, no best, a tie, or a
/// path with folders that matched by name only).
pub fn suffix_verdict(left: i64, has_best: bool, tie: bool, parts: i64, score: i64) -> i64 {
    if left <= 0 || !has_best || tie || (parts > 1 && score < 2) {
        return 0;
    }
    1
}
