// LMAP-AZ hand Rust (written first): Lair 5a1b2e62 src/backend/diagnostics.ts `redact` (253) and the constants
// REDACTED (12), EMAIL (13), HOME (14) as fns (LMAPAL-G2). `home` is a plain `&str`: the `homedir()` default stays on
// the host, at the boundary `home` is always a string (no Option, so no LMAPAS-G1). Each global regex of the TS is a
// byte loop (`match_*` gives the match end, or 0 for no match, and the end of the kept `$1` / `$1$2` text), applied
// in the TS order by `replace_all`, which counts every match in its kind's counter. `\b` and `/i` (no `u` flag) are
// ASCII; `\s` is the exact JS set (`space_len`). The result `{text, redactions}` is two entries (`redact_text` and
// the i64 record `redact_counts`, LMAPAH-G1 for the owned text field). README.md has the rows.
#![allow(dead_code)]

// ---------------------------------------------------------------- diagnostics.ts constants
pub fn redacted() -> String {
    "<redacted>".to_string()
}

pub fn email() -> String {
    "<email>".to_string()
}

pub fn home_mark() -> String {
    "<home>".to_string()
}

// the TS `Redactions`: counts per kind
pub struct Redactions {
    pub secrets: i64,
    pub emails: i64,
    pub paths: i64,
}

// ---------------------------------------------------------------- character classes (ASCII, as without the u flag)
fn is_alpha(c: u8) -> bool {
    (c >= 65 && c <= 90) || (c >= 97 && c <= 122)
}

fn is_digit(c: u8) -> bool {
    c >= 48 && c <= 57
}

// \w: [A-Za-z0-9_]
fn is_word(c: u8) -> bool {
    is_alpha(c) || is_digit(c) || c == 95
}

// \b at `i`: the bytes before and at `i` differ in being word chars (a non-ASCII byte is not a word char)
fn boundary(b: &[u8], i: usize) -> bool {
    let before = i > 0 && is_word(b[i - 1]);
    let at = i < b.len() && is_word(b[i]);
    before != at
}

// The JS `\s` char starting at `k` (U+0009-000D, U+0020, U+00A0, U+1680, U+2000-200A, U+2028, U+2029, U+202F,
// U+205F, U+3000, U+FEFF): its UTF-8 length, 0 if none.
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

// `\s*` from `k`: the end of the run of JS white space
fn skip_space(b: &[u8], k: usize) -> usize {
    let mut k = k;
    while k < b.len() {
        let s = space_len(b, k);
        if s == 0 {
            break;
        }
        k += s;
    }
    k
}

// The ASCII classes, by number: 0 [A-Za-z0-9_-], 1 [A-Za-z0-9], 2 [A-Za-z0-9_], 3 [0-9A-Z], 4 [0-9a-f] with /i,
// 5 [A-Za-z0-9._~+/=-], 6 [A-Za-z0-9_.-] (also the home lookahead [A-Za-z0-9._-]), 7 [A-Za-z0-9._%+-],
// 8 [A-Za-z0-9.-], 9 [A-Za-z]
fn in_class(c: u8, class: u8) -> bool {
    if class == 0 {
        return is_alpha(c) || is_digit(c) || c == 95 || c == 45;
    }
    if class == 1 {
        return is_alpha(c) || is_digit(c);
    }
    if class == 2 {
        return is_word(c);
    }
    if class == 3 {
        return (c >= 65 && c <= 90) || is_digit(c);
    }
    if class == 4 {
        return is_digit(c) || (c >= 97 && c <= 102) || (c >= 65 && c <= 70);
    }
    if class == 5 {
        return is_alpha(c) || is_digit(c) || c == 46 || c == 95 || c == 126 || c == 43 || c == 47 || c == 61 || c == 45;
    }
    if class == 6 {
        return is_alpha(c) || is_digit(c) || c == 95 || c == 46 || c == 45;
    }
    if class == 7 {
        return is_alpha(c) || is_digit(c) || c == 46 || c == 95 || c == 37 || c == 43 || c == 45;
    }
    if class == 8 {
        return is_alpha(c) || is_digit(c) || c == 46 || c == 45;
    }
    is_alpha(c)
}

// `[class]*` from `k` (greedy): the end of the run
fn run_end(b: &[u8], k: usize, class: u8) -> usize {
    let mut k = k;
    while k < b.len() && in_class(b[k], class) {
        k += 1;
    }
    k
}

// The negated classes with `\s`, by number: 0 [^&\s"'<>#], 1 [^\s,;&"'], 2 [^\\/\s"'`)]. A non-ASCII char is in the
// class unless it is JS white space.
fn in_rest(b: &[u8], k: usize, class: u8) -> bool {
    let c = b[k];
    if c >= 128 {
        return space_len(b, k) == 0;
    }
    if c == 32 || (c >= 9 && c <= 13) || c == 34 || c == 39 {
        return false;
    }
    if class == 0 {
        return c != 38 && c != 60 && c != 62 && c != 35;
    }
    if class == 1 {
        return c != 44 && c != 59 && c != 38;
    }
    c != 92 && c != 47 && c != 96 && c != 41
}

// `[^...]*` from `k` (greedy): the end of the run
fn rest_end(b: &[u8], k: usize, class: u8) -> usize {
    let mut k = k;
    while k < b.len() && in_rest(b, k, class) {
        k += 1;
    }
    k
}

// `w` (lowercase ASCII) at `at`, letters compared without case (/i)
fn fold_at(b: &[u8], at: usize, w: &[u8]) -> bool {
    if at + w.len() > b.len() {
        return false;
    }
    let mut k = 0;
    while k < w.len() {
        let c = b[at + k];
        let lower = if c >= 65 && c <= 90 { c + 32 } else { c };
        if lower != w[k] {
            return false;
        }
        k += 1;
    }
    true
}

// `w` at `at`, exact
fn same_at(b: &[u8], at: usize, w: &[u8]) -> bool {
    at + w.len() <= b.len() && b[at..at + w.len()] == *w
}

// ---------------------------------------------------------------- the secret list (replacement REDACTED)
// \b(?:sk|rk|pk)-(?:ant-|proj-|live-|test-)?[A-Za-z0-9_-]{16,}: the optional prefix is made of class chars, so the
// match is the whole class run after `sk-`, at least 16 long, with or without it
fn match_sk(b: &[u8], i: usize) -> usize {
    let c = b[i];
    if (c != 115 && c != 114 && c != 112) || !same_at(b, i + 1, b"k-") || !boundary(b, i) {
        return 0;
    }
    let e = run_end(b, i + 3, 0);
    if e - (i + 3) >= 16 { e } else { 0 }
}

// \bxai-[A-Za-z0-9_-]{16,}
fn match_xai(b: &[u8], i: usize) -> usize {
    if b[i] != 120 || !same_at(b, i, b"xai-") || !boundary(b, i) {
        return 0;
    }
    let e = run_end(b, i + 4, 0);
    if e - (i + 4) >= 16 { e } else { 0 }
}

// \bgh[pousr]_[A-Za-z0-9]{20,}
fn match_gh(b: &[u8], i: usize) -> usize {
    if b[i] != 103 || !same_at(b, i, b"gh") || i + 3 >= b.len() || !boundary(b, i) {
        return 0;
    }
    let c = b[i + 2];
    if (c != 112 && c != 111 && c != 117 && c != 115 && c != 114) || b[i + 3] != 95 {
        return 0;
    }
    let e = run_end(b, i + 4, 1);
    if e - (i + 4) >= 20 { e } else { 0 }
}

// \bgithub_pat_[A-Za-z0-9_]{20,}
fn match_pat(b: &[u8], i: usize) -> usize {
    if b[i] != 103 || !same_at(b, i, b"github_pat_") || !boundary(b, i) {
        return 0;
    }
    let e = run_end(b, i + 11, 2);
    if e - (i + 11) >= 20 { e } else { 0 }
}

// \bAKIA[0-9A-Z]{16}\b: exactly 16, then a word boundary
fn match_akia(b: &[u8], i: usize) -> usize {
    if b[i] != 65 || !same_at(b, i, b"AKIA") || i + 20 > b.len() || !boundary(b, i) {
        return 0;
    }
    let mut k = i + 4;
    while k < i + 20 {
        if !in_class(b[k], 3) {
            return 0;
        }
        k += 1;
    }
    if boundary(b, i + 20) { i + 20 } else { 0 }
}

// \bAIza[0-9A-Za-z_-]{30,}
fn match_aiza(b: &[u8], i: usize) -> usize {
    if b[i] != 65 || !same_at(b, i, b"AIza") || !boundary(b, i) {
        return 0;
    }
    let e = run_end(b, i + 4, 0);
    if e - (i + 4) >= 30 { e } else { 0 }
}

// \beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}: `.` is not a class char, so each run is maximal
fn match_jwt(b: &[u8], i: usize) -> usize {
    if b[i] != 101 || !same_at(b, i, b"eyJ") || !boundary(b, i) {
        return 0;
    }
    let e1 = run_end(b, i + 3, 0);
    if e1 - (i + 3) < 8 || e1 >= b.len() || b[e1] != 46 {
        return 0;
    }
    let e2 = run_end(b, e1 + 1, 0);
    if e2 - (e1 + 1) < 8 || e2 >= b.len() || b[e2] != 46 {
        return 0;
    }
    let e3 = run_end(b, e2 + 1, 0);
    if e3 - (e2 + 1) >= 8 { e3 } else { 0 }
}

// \b[0-9a-f]{32,}\b with /i: a shorter run would end before a hex char (no boundary), so only the whole run counts
fn match_hex(b: &[u8], i: usize) -> usize {
    if !in_class(b[i], 4) || !boundary(b, i) {
        return 0;
    }
    let e = run_end(b, i, 4);
    if e - i >= 32 && boundary(b, e) { e } else { 0 }
}

// ---------------------------------------------------------------- the rules with kept groups
// \b(Bearer|Basic)\s+[A-Za-z0-9._~+/=-]{8,} with /i -> `$1 REDACTED`; the class has no white space, so both runs
// are maximal. Result (end, end of $1).
fn match_bearer(b: &[u8], i: usize) -> (usize, usize) {
    if (b[i] | 32) != 98 || !boundary(b, i) {
        return (0, 0);
    }
    let mut g = 0;
    if fold_at(b, i, b"bearer") {
        g = i + 6;
    } else if fold_at(b, i, b"basic") {
        g = i + 5;
    }
    if g == 0 {
        return (0, 0);
    }
    let k = skip_space(b, g);
    if k == g {
        return (0, 0);
    }
    let e = run_end(b, k, 5);
    if e - k >= 8 { (e, g) } else { (0, 0) }
}

// ([?&](?:token|...|password)=)[^&\s"'<>#]+ with /i -> `$1REDACTED`: `$1` is the name with its `=` (one name at
// most is followed by `=`, so the order of the tests does not matter). Result (end, end of $1).
fn match_query(b: &[u8], i: usize) -> (usize, usize) {
    if b[i] != 63 && b[i] != 38 {
        return (0, 0);
    }
    let at = i + 1;
    let mut g = 0;
    if fold_at(b, at, b"token=") {
        g = at + 6;
    } else if fold_at(b, at, b"access_token=") {
        g = at + 13;
    } else if fold_at(b, at, b"refresh_token=") {
        g = at + 14;
    } else if fold_at(b, at, b"id_token=") {
        g = at + 9;
    } else if fold_at(b, at, b"code=") {
        g = at + 5;
    } else if fold_at(b, at, b"key=") {
        g = at + 4;
    } else if fold_at(b, at, b"api_key=") {
        g = at + 8;
    } else if fold_at(b, at, b"apikey=") {
        g = at + 7;
    } else if fold_at(b, at, b"secret=") {
        g = at + 7;
    } else if fold_at(b, at, b"signature=") {
        g = at + 10;
    } else if fold_at(b, at, b"sig=") {
        g = at + 4;
    } else if fold_at(b, at, b"auth=") {
        g = at + 5;
    } else if fold_at(b, at, b"password=") {
        g = at + 9;
    }
    if g == 0 {
        return (0, 0);
    }
    let e = rest_end(b, g, 0);
    if e > g { (e, g) } else { (0, 0) }
}

// One keyword of the name rule at `at`: token|secret|password|passwd|api[_-]?key|access[_-]?key|private[_-]?key
fn keyword_at(b: &[u8], at: usize) -> bool {
    if fold_at(b, at, b"token") || fold_at(b, at, b"secret") || fold_at(b, at, b"passwd") || fold_at(b, at, b"password") {
        return true;
    }
    let mut k = 0;
    if fold_at(b, at, b"api") {
        k = at + 3;
    } else if fold_at(b, at, b"access") {
        k = at + 6;
    } else if fold_at(b, at, b"private") {
        k = at + 7;
    }
    if k == 0 {
        return false;
    }
    if k < b.len() && (b[k] == 95 || b[k] == 45) && fold_at(b, k + 1, b"key") {
        return true;
    }
    fold_at(b, k, b"key")
}

// \b([A-Za-z0-9_.-]*(?:token|...)[A-Za-z0-9_.-]*)(\s*["']?\s*[:=]\s*)("[^"\n]*"|'[^'\n]*'|[^\s,;&"']+) with /i
// -> `$1$2REDACTED`. The keyword chars are name chars and `:` `=` white space and quotes are not, so $1 is the whole
// name run from `i` (whichever keyword the backtracking lands on), $2 starts at the run end, and every later part is
// fixed by its first char. Result (end, end of $2).
fn match_name(b: &[u8], i: usize) -> (usize, usize) {
    let n = b.len();
    if !in_class(b[i], 6) || !boundary(b, i) {
        return (0, 0);
    }
    let e1 = run_end(b, i, 6);
    let mut p = i;
    let mut found = false;
    while p < e1 {
        if keyword_at(b, p) {
            found = true;
            break;
        }
        p += 1;
    }
    if !found {
        return (0, 0);
    }
    let mut k = skip_space(b, e1);
    if k < n && (b[k] == 34 || b[k] == 39) {
        k = skip_space(b, k + 1);
    }
    if k >= n || (b[k] != 58 && b[k] != 61) {
        return (0, 0);
    }
    let g = skip_space(b, k + 1);
    if g >= n {
        return (0, 0);
    }
    let c = b[g];
    if c == 34 || c == 39 {
        let mut q = g + 1;
        while q < n && b[q] != c && b[q] != 10 {
            q += 1;
        }
        if q < n && b[q] == c {
            return (q + 1, g);
        }
        return (0, 0);
    }
    let e = rest_end(b, g, 1);
    if e > g { (e, g) } else { (0, 0) }
}

// ---------------------------------------------------------------- email and paths
// [A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}: `@` ends the local run; the domain run gives back chars until a
// `.` (not its first char) is followed by two letters or more (the last such `.` wins)
fn match_email(b: &[u8], i: usize) -> usize {
    let n = b.len();
    if !in_class(b[i], 7) {
        return 0;
    }
    let e1 = run_end(b, i, 7);
    if e1 >= n || b[e1] != 64 {
        return 0;
    }
    let d = e1 + 1;
    let de = run_end(b, d, 8);
    let mut p = de;
    while p > d + 1 {
        p -= 1;
        if b[p] == 46 {
            let le = run_end(b, p + 1, 9);
            if le - (p + 1) >= 2 {
                return le;
            }
        }
    }
    0
}

// `home` (regex-escaped, so literal) followed by no [A-Za-z0-9._-]
fn match_home(b: &[u8], i: usize, h: &[u8]) -> usize {
    let e = i + h.len();
    if b[i] != h[0] || !same_at(b, i, h) {
        return 0;
    }
    if e < b.len() && in_class(b[e], 6) {
        return 0;
    }
    e
}

// (?:\/Users|\/home|\b[A-Za-z]:\\Users)[\\/][^\\/\s"'`)]+
fn match_users(b: &[u8], i: usize) -> usize {
    let n = b.len();
    let c = b[i];
    let mut k = 0;
    if c == 47 {
        if same_at(b, i, b"/Users") {
            k = i + 6;
        } else if same_at(b, i, b"/home") {
            k = i + 5;
        }
    } else if is_alpha(c) && same_at(b, i + 1, b":\\Users") && boundary(b, i) {
        k = i + 8;
    }
    if k == 0 || k >= n || (b[k] != 92 && b[k] != 47) {
        return 0;
    }
    let e = rest_end(b, k + 1, 2);
    if e > k + 1 { e } else { 0 }
}

// ---------------------------------------------------------------- the replace loop
// The match of rule `kind` at `i`: 0-7 the secret list, 8 Bearer / Basic, 9 query, 10 name, 11 email, 12 home,
// 13 user folders. Result (end, end of the kept text); end 0 is no match (a match is never empty).
fn match_at(b: &[u8], i: usize, kind: u8, home: &[u8]) -> (usize, usize) {
    if kind == 0 {
        return (match_sk(b, i), i);
    }
    if kind == 1 {
        return (match_xai(b, i), i);
    }
    if kind == 2 {
        return (match_gh(b, i), i);
    }
    if kind == 3 {
        return (match_pat(b, i), i);
    }
    if kind == 4 {
        return (match_akia(b, i), i);
    }
    if kind == 5 {
        return (match_aiza(b, i), i);
    }
    if kind == 6 {
        return (match_jwt(b, i), i);
    }
    if kind == 7 {
        return (match_hex(b, i), i);
    }
    if kind == 8 {
        return match_bearer(b, i);
    }
    if kind == 9 {
        return match_query(b, i);
    }
    if kind == 10 {
        return match_name(b, i);
    }
    if kind == 11 {
        return (match_email(b, i), i);
    }
    if kind == 12 {
        return (match_home(b, i, home), i);
    }
    (match_users(b, i), i)
}

// value.replace(pattern, ...) with a global regex: every match from left to right, the search going on after it;
// each match counts once in its kind's counter.
fn replace_all(t: &str, kind: u8, home: &str, c: &mut Redactions) -> String {
    let b = t.as_bytes();
    let mut out = String::with_capacity(t.len());
    let mut count = 0;
    let mut run = 0;
    let mut i = 0;
    while i < b.len() {
        let (e, keep) = match_at(b, i, kind, home.as_bytes());
        if e == 0 {
            i += 1;
            continue;
        }
        out.push_str(&t[run..i]);
        if kind <= 7 {
            out.push_str("<redacted>");
        } else if kind == 8 {
            out.push_str(&t[i..keep]);
            out.push_str(" <redacted>");
        } else if kind <= 10 {
            out.push_str(&t[i..keep]);
            out.push_str("<redacted>");
        } else if kind == 11 {
            out.push_str("<email>");
        } else if kind == 12 {
            out.push_str("~");
        } else {
            out.push_str("<home>");
        }
        count += 1;
        i = e;
        run = e;
    }
    out.push_str(&t[run..]);
    if kind <= 10 {
        c.secrets += count;
    } else if kind == 11 {
        c.emails += count;
    } else {
        c.paths += count;
    }
    out
}

// JS `.length > 1` of the home (UTF-16 units; a 4-byte char is two)
fn units_over_one(h: &[u8]) -> bool {
    let mut units = 0;
    let mut k = 0;
    while k < h.len() {
        let c = h[k];
        if c >= 240 {
            units += 2;
        } else if c < 128 || c >= 192 {
            units += 1;
        }
        k += 1;
    }
    units > 1
}

// home.replace(/\\/g, '/')
fn slash_home(h: &str) -> String {
    let b = h.as_bytes();
    let mut out = String::with_capacity(h.len());
    let mut run = 0;
    let mut k = 0;
    while k < b.len() {
        if b[k] == 92 {
            out.push_str(&h[run..k]);
            out.push_str("/");
            run = k + 1;
        }
        k += 1;
    }
    out.push_str(&h[run..]);
    out
}

// The rules in the TS order. Homes: `new Set([home, home with \ -> /])`, length > 1, longest first; the two have
// the same length (one byte each way), so the stable sort keeps `home` first and the slash form (when it differs) next.
fn redact(text: &str, home: &str, c: &mut Redactions) -> String {
    let mut value = replace_all(text, 0, home, c);
    value = replace_all(&value, 1, home, c);
    value = replace_all(&value, 2, home, c);
    value = replace_all(&value, 3, home, c);
    value = replace_all(&value, 4, home, c);
    value = replace_all(&value, 5, home, c);
    value = replace_all(&value, 6, home, c);
    value = replace_all(&value, 7, home, c);
    value = replace_all(&value, 8, home, c);
    value = replace_all(&value, 9, home, c);
    value = replace_all(&value, 10, home, c);
    value = replace_all(&value, 11, home, c);
    if units_over_one(home.as_bytes()) {
        value = replace_all(&value, 12, home, c);
        let slash = slash_home(home);
        if !same_at(slash.as_bytes(), 0, home.as_bytes()) {
            value = replace_all(&value, 12, &slash, c);
        }
    }
    replace_all(&value, 13, home, c)
}

// redact(text, home).text
pub fn redact_text(text: &str, home: &str) -> String {
    let mut c = Redactions { secrets: 0, emails: 0, paths: 0 };
    redact(text, home, &mut c)
}

// redact(text, home).redactions
pub fn redact_counts(text: &str, home: &str) -> Redactions {
    let mut c = Redactions { secrets: 0, emails: 0, paths: 0 };
    redact(text, home, &mut c);
    c
}

// Share draft pieces from Lair 8bd72631.
// Same unreachable length guards as the Pruv side (LMAPEZ-C1, LMAPHM-G2).
const TEXT_LIMIT: i64 = 1 << 30;
use std::collections::HashSet;

pub fn share_turn_limit() -> i64 { 100 }
pub fn share_file_limit() -> i64 { 20 }
pub fn share_text_bytes() -> i64 { 524288 }
pub fn share_image_bytes() -> i64 { 2097152 }
pub fn share_total_bytes() -> i64 { 8388608 }
pub fn share_path_prefix() -> &'static str { "/lair/share/" }

pub fn share_link(base: &str, id: &str, key: &str) -> String {
    let mut end = base.len();
    while end > 0 && base.as_bytes()[end - 1] == b'/' {
        end -= 1;
    }
    let mut out = String::with_capacity(end + 15 + id.len() + key.len());
    out.push_str(&base[..end]);
    out.push_str(share_path_prefix());
    out.push_str(id);
    out.push_str("#k=");
    out.push_str(key);
    out
}

pub fn image_mime(ext: &str) -> i64 {
    if ext == "png" { return 1; }
    if ext == "jpg" || ext == "jpeg" { return 2; }
    if ext == "gif" { return 3; }
    if ext == "webp" { return 4; }
    0
}

pub fn pick_turns(wanted: &[String], turn_ids: &[String], completed: &[bool]) -> Vec<i64> {
    let mut selected = HashSet::new();
    let mut j = 0;
    while j < wanted.len() {
        selected.insert(wanted[j].as_str());
        j += 1;
    }
    let mut out = Vec::new();
    let mut included = 0;
    let mut i = 0;
    while i < turn_ids.len() {
        if selected.contains(turn_ids[i].as_str()) {
            let mut code = 0;
            if !completed[i] {
                code = 1;
            } else if included >= share_turn_limit() {
                code = 2;
            } else {
                included += 1;
            }
            out.push(i as i64);
            out.push(code);
        }
        i += 1;
    }
    out
}

pub fn base_name(name: &str) -> String {
    let mut start = name.len();
    while start > 0 && name.as_bytes()[start - 1] != b'/' && name.as_bytes()[start - 1] != b'\\' {
        start -= 1;
    }
    if start == name.len() { return name.to_owned(); }
    name[start..].to_owned()
}

pub fn base_names(names: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < names.len() {
        out.push(base_name(&names[i]));
        i += 1;
    }
    out
}

fn capped_count(left: i64, right: i64) -> i64 {
    const CAP: i64 = 4611686018427387904;
    if right >= CAP || left >= CAP - right { return CAP; }
    left + right
}

pub fn add_counts(into: Redactions, more: Redactions) -> Redactions {
    Redactions {
        secrets: capped_count(into.secrets, more.secrets),
        emails: capped_count(into.emails, more.emails),
        paths: capped_count(into.paths, more.paths),
    }
}

fn mask_line(line: &str, home: &str) -> String {
    if line.len() as i64 > TEXT_LIMIT { return String::with_capacity(0); }
    redact_text(line, home)
}

fn line_counts(line: &str, home: &str) -> Redactions {
    if line.len() as i64 > TEXT_LIMIT { return Redactions { secrets: 0, emails: 0, paths: 0 }; }
    redact_counts(line, home)
}

pub fn mask_lines(items: &[String], home: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < items.len() {
        out.push(mask_line(&items[i], home));
        i += 1;
    }
    out
}

pub fn list_counts(items: &[String], home: &str) -> Redactions {
    let mut out = Redactions { secrets: 0, emails: 0, paths: 0 };
    let mut i = 0;
    while i < items.len() {
        out = add_counts(out, line_counts(&items[i], home));
        i += 1;
    }
    out
}

pub fn prompt_counts(prompt: &str, engine: &str, model: &str, home: &str) -> Redactions {
    let extra = add_counts(redact_counts(engine, home), redact_counts(model, home));
    add_counts(redact_counts(prompt, home), extra)
}

pub fn has_report(verified: &[String], unverified: &[String], remaining: &[String]) -> bool {
    !verified.is_empty() || !unverified.is_empty() || !remaining.is_empty()
}

pub fn report_counts(v: &[String], u: &[String], r: &[String], home: &str) -> Redactions {
    let first = add_counts(list_counts(v, home), list_counts(u, home));
    add_counts(first, list_counts(r, home))
}

fn append_report_line(mut out: String, line: &str) -> String {
    if out.len() <= 274877906944 {
        out.push_str("\n- ");
        if line.len() as i64 <= TEXT_LIMIT { out.push_str(line); }
    }
    out
}

fn append_report(mut out: String, lines: &[String], head: &str, separator: bool) -> String {
    if !lines.is_empty() {
        if out.len() <= 274877906944 {
            if separator { out.push_str("\n\n"); }
            out.push_str(head);
        }
        let mut i = 0;
        while i < lines.len() {
            out = append_report_line(out, &lines[i]);
            i += 1;
        }
    }
    out
}

pub fn report_text(v: &[String], u: &[String], r: &[String], head_v: &str, head_u: &str, head_r: &str) -> String {
    let mut out = String::with_capacity(0);
    out = append_report(out, v, head_v, false);
    out = append_report(out, u, head_u, !v.is_empty());
    append_report(out, r, head_r, !v.is_empty() || !u.is_empty())
}

pub fn has_nul(bytes: &[u8]) -> bool {
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0 { return true; }
        i += 1;
    }
    false
}

fn file_key(turn_id: &str, path: &str) -> String {
    let mut key = String::with_capacity(0);
    if turn_id.len() as i64 <= TEXT_LIMIT && path.len() as i64 <= TEXT_LIMIT {
        key = String::with_capacity(turn_id.len() + 1 + path.len());
        key.push_str(turn_id);
        key.push('\0');
        key.push_str(path);
    }
    key
}

pub fn first_files(turn_ids: &[String], paths: &[String]) -> Vec<i64> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut i = 0;
    while i < turn_ids.len() {
        let key = file_key(&turn_ids[i], &paths[i]);
        if !seen.contains(&key) {
            seen.insert(key);
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

pub fn find_turn(included_ids: &[String], id: &str) -> i64 {
    let mut i = 0;
    while i < included_ids.len() {
        if included_ids[i] == id { return i as i64; }
        i += 1;
    }
    -1
}

fn live_result(path: &str, paths: &[String], deleted: &[bool]) -> bool {
    let mut i = 0;
    while i < paths.len() {
        if !deleted[i] && paths[i] == path { return true; }
        i += 1;
    }
    false
}

pub fn in_result(path: &str, result_paths: &[String], change_paths: &[String], change_deleted: &[bool],
                 ck_paths: &[String], ck_deleted: &[bool]) -> bool {
    find_turn(result_paths, path) >= 0
        || live_result(path, change_paths, change_deleted)
        || live_result(path, ck_paths, ck_deleted)
}

pub fn pre_gate(counted: i64, turn_index: i64, foreign: bool, in_result: bool, has_spot: bool) -> i64 {
    if counted >= share_file_limit() { return 1; }
    if turn_index < 0 { return 2; }
    if foreign { return 3; }
    if !in_result { return 4; }
    if !has_spot { return 5; }
    0
}

pub fn body_gate(is_image: bool, byte_len: i64, has_nul: bool, utf8_ok: bool) -> i64 {
    if is_image {
        if byte_len > share_image_bytes() { return 6; }
    } else {
        if byte_len > share_text_bytes() { return 7; }
        if has_nul || !utf8_ok { return 8; }
    }
    0
}

pub fn total_gate(size: i64, raw_size: i64, grow: i64, raw_grow: i64) -> i64 {
    if size + grow > share_total_bytes() || raw_size + raw_grow > share_total_bytes() { return 9; }
    0
}
