// LMAP-BD hand Rust: Lair 7afd7290 src/backend/project-files.ts — splitGlobList (49), globSource (63), the source
// text of globRegexes (104), splitLines (134), the literal escape of replaceMatcher (141, `regex == false`),
// expandReplacement (164), clipLine (181), checkName (188), writeParts (194). Written first; root.pruv ports it with
// the same functions in the same order.
//
// Text is walked as UTF-8 bytes where the TS only tests ASCII (globSource walks `glob[i]` per UTF-16 unit and
// `for (const c of ...)` per code point; every test is an ASCII unit, every cut sits next to an ASCII byte, so the
// pieces are the same strings). `.length` limits and clipLine positions are UTF-16 units (`unit_len`, `unit_slice`).
// `trim()` is ASCII (KD-1). Result splits (LMAPAH-G1 / LG-11): splitLines as `split_lines_lines` + `split_lines_seps`,
// globRegexes as a flag + two source texts, writeParts as a code + the parts. expandReplacement's `index` is a byte
// offset into `line` (README).

// ---------------------------------------------------------------- constants (LMAPAL-G2)
pub fn line_text() -> i64 {
    300
}

// ---------------------------------------------------------------- splitGlobList
// the ASCII part of the JS `trim()` set (KD-1)
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// split on `,` outside `{}`, then trim each item and drop the empty ones (one pass: an item is pushed trimmed)
pub fn split_glob_list(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let n = b.len();
    let mut out: Vec<String> = Vec::new();
    let mut depth: i64 = 0;
    let mut start = 0usize;
    let mut k = 0usize;
    while k <= n {
        if k == n || (b[k] == b',' && depth == 0) {
            let mut lo = start;
            let mut hi = k;
            while lo < hi && is_space(b[lo]) {
                lo += 1;
            }
            while hi > lo && is_space(b[hi - 1]) {
                hi -= 1;
            }
            if lo < hi {
                out.push(text[lo..hi].to_string());
            }
            start = k + 1;
        } else if b[k] == b'{' {
            depth += 1;
        } else if b[k] == b'}' && depth > 0 {
            depth -= 1;
        }
        k += 1;
    }
    out
}

// ---------------------------------------------------------------- escapes
// set 0: globSource's `/[.+^$()|\\{}\]]/`; set 1: the `[...]` body's `/[\\\]^]/`; set 2: replaceMatcher's
// `/[.*+?^${}()|[\]\\]/`
fn escaped(set: i64, c: u8) -> bool {
    if set == 1 {
        return c == b'\\' || c == b']' || c == b'^';
    }
    if c == b'.' || c == b'+' || c == b'^' || c == b'$' || c == b'(' || c == b')' || c == b'|' || c == b'\\'
        || c == b'{' || c == b'}' || c == b']' {
        return true;
    }
    set == 2 && (c == b'*' || c == b'?' || c == b'[')
}

// out + s[lo..hi] with `\` before each byte of the set (`replace(re, '\\$&')`)
fn push_escaped(mut out: String, s: &str, lo: usize, hi: usize, set: i64) -> String {
    let b = s.as_bytes();
    let mut run = lo;
    let mut k = lo;
    while k < hi {
        if escaped(set, b[k]) {
            out.push_str(&s[run..k]);
            out.push('\\');
            out.push(b[k] as char);
            run = k + 1;
        }
        k += 1;
    }
    out.push_str(&s[run..hi]);
    out
}

// ---------------------------------------------------------------- globSource
// `*`, `?`, `[`, `{`: the bytes globSource gives their own branch
fn glob_meta(c: u8) -> bool {
    c == b'*' || c == b'?' || c == b'[' || c == b'{'
}

// glob.indexOf(c, from), -1 when not found (or from past the end)
fn index_of(s: &[u8], c: u8, from: usize) -> i64 {
    let mut k = from;
    while k < s.len() {
        if s[k] == c {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// The `{a,b}` alternatives recurse on strict slices of `glob` (README). A run of plain bytes is one else-branch
// step per byte in the TS; here it is pushed at once with the same escapes.
pub fn glob_source(glob: &str) -> String {
    let g = glob.as_bytes();
    let n = g.len();
    let mut out = String::with_capacity(n);
    let mut i = 0usize;
    while i < n {
        let c = g[i];
        if c == b'*' {
            if i + 1 < n && g[i + 1] == b'*' {
                let before = i == 0 || g[i - 1] == b'/';
                if before && i + 2 < n && g[i + 2] == b'/' {
                    out.push_str("(?:.*/)?");
                    i += 2;
                } else if i > 0 && g[i - 1] == b'/' && i + 2 >= n {
                    // out.slice(0, -1): the `/` just pushed, or the `?` of a `**/` right before
                    out.truncate(out.len() - 1);
                    out.push_str("(?:/.*)?");
                    i += 1;
                } else {
                    out.push_str(".*");
                    i += 1;
                }
            } else {
                out.push_str("[^/]*");
            }
            i += 1;
        } else if c == b'?' {
            out.push_str("[^/]");
            i += 1;
        } else if c == b'[' {
            let close = index_of(g, b']', i + 2);
            if close < 0 {
                out.push_str("\\[");
                i += 1;
                continue;
            }
            let close = close as usize;
            let negate = g[i + 1] == b'!' || g[i + 1] == b'^';
            let mut lo = i + 1;
            out.push('[');
            if negate {
                lo += 1;
                out.push('^');
            }
            out = push_escaped(out, glob, lo, close, 1);
            out.push(']');
            i = close + 1;
        } else if c == b'{' {
            let mut depth: i64 = 0;
            let mut close: i64 = -1;
            let mut j = i;
            while j < n {
                if g[j] == b'{' {
                    depth += 1;
                } else if g[j] == b'}' {
                    depth -= 1;
                    if depth == 0 {
                        close = j as i64;
                        break;
                    }
                }
                j += 1;
            }
            if close < 0 {
                out.push_str("\\{");
                i += 1;
                continue;
            }
            let close = close as usize;
            out.push_str("(?:");
            let mut part = i + 1;
            let mut inner: i64 = 0;
            let mut k = i + 1;
            while k < close {
                if g[k] == b'{' {
                    inner += 1;
                } else if g[k] == b'}' {
                    inner -= 1;
                }
                if g[k] == b',' && inner == 0 {
                    out.push_str(&glob_source(&glob[part..k]));
                    out.push('|');
                    part = k + 1;
                }
                k += 1;
            }
            out.push_str(&glob_source(&glob[part..close]));
            out.push(')');
            i = close + 1;
        } else {
            let mut j = i + 1;
            while j < n && !glob_meta(g[j]) {
                j += 1;
            }
            out = push_escaped(out, glob, i, j, 0);
            i = j;
        }
    }
    out
}

// ---------------------------------------------------------------- globRegexes (source text)
// rooted: `./` or `/` first; body: that prefix (one `./` or `/`) and the trailing `/`s cut off
fn body_lo(pattern: &str) -> usize {
    let p = pattern.as_bytes();
    if p.len() >= 2 && p[0] == b'.' && p[1] == b'/' {
        return 2;
    }
    if !p.is_empty() && p[0] == b'/' {
        return 1;
    }
    0
}

fn body_hi(pattern: &str, lo: usize) -> usize {
    let p = pattern.as_bytes();
    let mut hi = p.len();
    while hi > lo && p[hi - 1] == b'/' {
        hi -= 1;
    }
    hi
}

// `^${globSource(body)}$` (dir false) or `^${globSource(`${body}/**`)}$` (dir true), body with `**/` in front when
// the pattern is not rooted and the body does not start with it
fn glob_regex(pattern: &str, dir: bool) -> String {
    let lo = body_lo(pattern);
    let hi = body_hi(pattern, lo);
    let p = pattern.as_bytes();
    let mut body = String::with_capacity(hi - lo + 6);
    if lo == 0 && !(hi - lo >= 3 && p[0] == b'*' && p[1] == b'*' && p[2] == b'/') {
        body.push_str("**/");
    }
    body.push_str(&pattern[lo..hi]);
    if dir {
        body.push_str("/**");
    }
    let mut out = String::with_capacity(2 * body.len() + 2);
    out.push('^');
    out.push_str(&glob_source(&body));
    out.push('$');
    out
}

// globRegexes(pattern) is [] (true) or two regexes (false)
pub fn glob_regex_empty(pattern: &str) -> bool {
    let lo = body_lo(pattern);
    body_hi(pattern, lo) == lo
}

// the first regex's source ('' when glob_regex_empty)
pub fn glob_regex_file(pattern: &str) -> String {
    if glob_regex_empty(pattern) {
        return String::new();
    }
    glob_regex(pattern, false)
}

// the second regex's source (`body/**`; '' when glob_regex_empty)
pub fn glob_regex_dir(pattern: &str) -> String {
    if glob_regex_empty(pattern) {
        return String::new();
    }
    glob_regex(pattern, true)
}

// ---------------------------------------------------------------- splitLines
// text.split(/(\r\n|\n)/): the line ends at a `\n`; a `\r` right before it (inside the line) goes with the separator
pub fn split_lines_lines(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let mut lines: Vec<String> = Vec::new();
    let mut start = 0usize;
    let mut k = 0usize;
    while k < b.len() {
        if b[k] == b'\n' {
            let mut end = k;
            if k > start && b[k - 1] == b'\r' {
                end = k - 1;
            }
            lines.push(text[start..end].to_string());
            start = k + 1;
        }
        k += 1;
    }
    lines.push(text[start..].to_string());
    lines
}

// the separators: `\r\n` or `\n` per line, '' after the last
pub fn split_lines_seps(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let mut seps: Vec<String> = Vec::new();
    let mut start = 0usize;
    let mut k = 0usize;
    while k < b.len() {
        if b[k] == b'\n' {
            if k > start && b[k - 1] == b'\r' {
                seps.push("\r\n".to_string());
            } else {
                seps.push("\n".to_string());
            }
            start = k + 1;
        }
        k += 1;
    }
    seps.push(String::new());
    seps
}

// ---------------------------------------------------------------- replaceMatcher (regex == false)
// query.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
pub fn literal_source(query: &str) -> String {
    push_escaped(String::with_capacity(query.len()), query, 0, query.len(), 2)
}

// ---------------------------------------------------------------- expandReplacement
fn is_digit(c: u8) -> bool {
    c >= b'0' && c <= b'9'
}

// found[m] ?? '' for 1 <= m < found.length (groups[m - 1], '' when the group did not take part)
fn group<'a>(groups: &'a [String], group_has: &[bool], m: usize) -> &'a str {
    if group_has[m - 1] {
        return &groups[m - 1];
    }
    ""
}

// names[q] === replacement[lo..hi]: one `$<name>` key test (a fn on both sides: Pruv reads a Vec<String> element
// only as a direct `str` argument, LG-14)
fn name_is(name: &str, replacement: &str, lo: usize, hi: usize) -> bool {
    name.as_bytes() == &replacement.as_bytes()[lo..hi]
}

// replacement.replace(/\$(\$|&|`|'|\d{1,2}|<[^>]*>)/g, ...): the match is `matched` at byte `index` of `line`;
// `groups` / `group_has` are found[1..]; `has_named` is `found.groups !== undefined`, `names` / `named` its keys and
// values ('' for an unmatched one), found by a linear scan (a null-prototype object: only own keys)
#[allow(clippy::too_many_arguments)]
pub fn expand_replacement(replacement: &str, matched: &str, index: i64, line: &str, groups: &[String],
                          group_has: &[bool], has_named: bool, names: &[String], named: &[String]) -> String {
    let r = replacement.as_bytes();
    let n = r.len();
    let count = groups.len() + 1;
    let at = index as usize;
    let mut out = String::with_capacity(n);
    let mut run = 0usize;
    let mut k = 0usize;
    while k + 1 < n {
        if r[k] != b'$' {
            k += 1;
            continue;
        }
        let t = r[k + 1];
        if t == b'$' {
            out.push_str(&replacement[run..k]);
            out.push('$');
            k += 2;
            run = k;
        } else if t == b'&' {
            out.push_str(&replacement[run..k]);
            out.push_str(matched);
            k += 2;
            run = k;
        } else if t == b'`' {
            out.push_str(&replacement[run..k]);
            out.push_str(&line[..at]);
            k += 2;
            run = k;
        } else if t == b'\'' {
            out.push_str(&replacement[run..k]);
            out.push_str(&line[at + matched.len()..]);
            k += 2;
            run = k;
        } else if is_digit(t) {
            let one = (t - b'0') as usize;
            let mut end = k + 2;
            if end < n && is_digit(r[end]) {
                end += 1;
            }
            out.push_str(&replacement[run..k]);
            let two = if end - k == 3 { one * 10 + (r[k + 2] - b'0') as usize } else { 0 };
            if end - k == 3 && two >= 1 && two < count {
                out.push_str(group(groups, group_has, two));
            } else if one >= 1 && one < count {
                out.push_str(group(groups, group_has, one));
                out.push_str(&replacement[k + 2..end]);
            } else {
                out.push_str(&replacement[k..end]);
            }
            k = end;
            run = k;
        } else if t == b'<' {
            let close = index_of(r, b'>', k + 2);
            if close < 0 {
                k += 1;
                continue;
            }
            let close = close as usize;
            out.push_str(&replacement[run..k]);
            if has_named {
                let mut q = 0usize;
                while q < names.len() {
                    if name_is(&names[q], replacement, k + 2, close) {
                        out.push_str(&named[q]);
                        break;
                    }
                    q += 1;
                }
            } else {
                out.push_str(&replacement[k..close + 1]);
            }
            k = close + 1;
            run = k;
        } else {
            k += 1;
        }
    }
    out.push_str(&replacement[run..]);
    out
}

// ---------------------------------------------------------------- clipLine
// UTF-16 units of s: one per byte that is not a continuation byte, two for a 4-byte lead
fn unit_len(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut units: i64 = 0;
    let mut k = 0usize;
    while k < b.len() {
        let c = b[k];
        if c < 128 || c >= 192 {
            units += 1;
            if c >= 240 {
                units += 1;
            }
        }
        k += 1;
    }
    units
}

// end <= LINE_TEXT ? 0 : Math.max(0, Math.min(start - 60, length - LINE_TEXT))
fn clip_offset(length: i64, start: i64, end: i64) -> i64 {
    if end <= line_text() {
        return 0;
    }
    let mut offset = start - 60;
    if length - line_text() < offset {
        offset = length - line_text();
    }
    if offset < 0 {
        offset = 0;
    }
    offset
}

// s.slice(a, b) in UTF-16 units; a pair cut by either end is left out (KD-3)
fn unit_slice(s: &str, a: i64, b: i64) -> String {
    let t = s.as_bytes();
    let mut units: i64 = 0;
    let mut lo = t.len();
    let mut k = 0usize;
    while k < t.len() {
        let c = t[k];
        if c < 128 || c >= 192 {
            let mut w: i64 = 1;
            if c >= 240 {
                w = 2;
            }
            if lo == t.len() && units >= a {
                lo = k;
            }
            if units + w > b {
                break;
            }
            units += w;
        }
        k += 1;
    }
    if lo > k {
        lo = k;
    }
    s[lo..k].to_string()
}

// clipLine(...).lineText
pub fn clip_line_text(line: &str, start: i64, end: i64) -> String {
    let length = unit_len(line);
    if length <= line_text() {
        return line.to_string();
    }
    let offset = clip_offset(length, start, end);
    unit_slice(line, offset, offset + line_text())
}

// clipLine(...).offset
pub fn clip_line_offset(line: &str, start: i64, end: i64) -> i64 {
    let length = unit_len(line);
    if length <= line_text() {
        return 0;
    }
    clip_offset(length, start, end)
}

// ---------------------------------------------------------------- checkName, writeParts
// A-Z -> a-z
fn lower(c: u8) -> u8 {
    if c >= b'A' && c <= b'Z' {
        return c + 32;
    }
    c
}

// checkName passes (true) or throws nameInvalid (false). `toLowerCase() === '.git'` is the A-Z fold: no other code
// point lower-cases to `.`, `g`, `i` or `t` (README). `length > 255` counts UTF-16 units.
pub fn check_name(name: &str) -> bool {
    let b = name.as_bytes();
    let n = b.len();
    if n == 0 || (n == 1 && b[0] == b'.') || (n == 2 && b[0] == b'.' && b[1] == b'.') {
        return false;
    }
    let mut k = 0usize;
    while k < n {
        if b[k] == 0 || b[k] == b'\\' {
            return false;
        }
        k += 1;
    }
    if n == 4 && b[0] == b'.' && lower(b[1]) == b'g' && lower(b[2]) == b'i' && lower(b[3]) == b't' {
        return false;
    }
    unit_len(name) <= 255
}

// path.replace(/\/+$/, '').length in bytes
fn rel_end(path: &str) -> usize {
    let p = path.as_bytes();
    let mut hi = p.len();
    while hi > 0 && p[hi - 1] == b'/' {
        hi -= 1;
    }
    hi
}

// writeParts: 0 passes, 1 pathInvalid (empty or over 4096 units), 2 nameInvalid (a part fails checkName)
pub fn write_parts_code(path: &str) -> i64 {
    let hi = rel_end(path);
    if hi == 0 || unit_len(&path[..hi]) > 4096 {
        return 1;
    }
    let p = path.as_bytes();
    let mut start = 0usize;
    let mut k = 0usize;
    while k <= hi {
        if k == hi || p[k] == b'/' {
            if !check_name(&path[start..k]) {
                return 2;
            }
            start = k + 1;
        }
        k += 1;
    }
    0
}

// writeParts' parts (rel.split('/')); [] when write_parts_code is not 0
pub fn write_parts(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    if write_parts_code(path) != 0 {
        return parts;
    }
    let hi = rel_end(path);
    let p = path.as_bytes();
    let mut start = 0usize;
    let mut k = 0usize;
    while k <= hi {
        if k == hi || p[k] == b'/' {
            parts.push(path[start..k].to_string());
            start = k + 1;
        }
        k += 1;
    }
    parts
}
