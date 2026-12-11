// LMAP-AZ / LMAP-AAB hand Rust (written first): Lair dc75b4738 src/backend/diagnostics.ts `redact` and the constants
// REDACTED, EMAIL, HOME as fns (LMAPAL-G2). `home` is a plain `&str`: the `homedir()` default stays on the host, at
// the boundary `home` is always a string (no Option, so no LMAPAS-G1). Each global regex of the TS is a byte loop
// (`match_*` gives `Some` match end, or a `Hit` with the end of the kept `$1` / `$1$2` text), applied in the TS order
// by `replace_all`, one `Rule` per pass, which counts every match in its rule's counter. `\b` and `/i` (no `u` flag)
// are ASCII; `\s` is the exact JS set (`space_len`). The one entry `redact` gives `{ text, redactions }`; the counters
// are i64 because the llvm back end refuses small-int fields next to a String field (LMAPUS-L1). README.md has the rows.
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

// the TS result `{ text, redactions }`
pub struct Redacted {
    pub text: String,
    pub redactions: Redactions,
}

// One replace pass of `redact`, in the TS order
#[derive(Clone, Copy)]
enum Rule {
    Cookie,
    Sk,
    Xai,
    Gh,
    Pat,
    Akia,
    Aiza,
    Jwt,
    Hex,
    Bearer,
    Query,
    Name,
    Email,
    Home,
    Users,
}

// A match: its end, and the end of the kept text at its start (the start itself when nothing is kept)
struct Hit {
    end: usize,
    keep: usize,
}

// The ASCII classes: [A-Za-z0-9_-], [A-Za-z0-9], [A-Za-z0-9_], [0-9A-Z], [0-9a-f] with /i, [A-Za-z0-9._~+/=-],
// [A-Za-z0-9_.-] (also `[\w.-]` and the home lookahead [A-Za-z0-9._-]), [A-Za-z0-9._%+-], [A-Za-z0-9.-], [A-Za-z]
#[derive(Clone, Copy)]
enum Class {
    Key,
    Alnum,
    Word,
    UpperDigit,
    Hex,
    Bearer,
    Name,
    Local,
    Domain,
    Alpha,
}

// The negated classes with `\s`: [^&\s"'<>#], [^\s,;&"'], [^\\/\s"'`)]
#[derive(Clone, Copy)]
enum Rest {
    Query,
    Value,
    Segment,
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

fn in_class(c: u8, class: Class) -> bool {
    match class {
        Class::Key => is_alpha(c) || is_digit(c) || c == 95 || c == 45,
        Class::Alnum => is_alpha(c) || is_digit(c),
        Class::Word => is_word(c),
        Class::UpperDigit => (c >= 65 && c <= 90) || is_digit(c),
        Class::Hex => is_digit(c) || (c >= 97 && c <= 102) || (c >= 65 && c <= 70),
        Class::Bearer => {
            is_alpha(c) || is_digit(c) || c == 46 || c == 95 || c == 126 || c == 43 || c == 47 || c == 61 || c == 45
        }
        Class::Name => is_alpha(c) || is_digit(c) || c == 95 || c == 46 || c == 45,
        Class::Local => is_alpha(c) || is_digit(c) || c == 46 || c == 95 || c == 37 || c == 43 || c == 45,
        Class::Domain => is_alpha(c) || is_digit(c) || c == 46 || c == 45,
        Class::Alpha => is_alpha(c),
    }
}

// `[class]*` from `k` (greedy): the end of the run
fn run_end(b: &[u8], k: usize, class: Class) -> usize {
    let mut k = k;
    while k < b.len() && in_class(b[k], class) {
        k += 1;
    }
    k
}

// A non-ASCII char is in a negated class unless it is JS white space.
fn in_rest(b: &[u8], k: usize, class: Rest) -> bool {
    let c = b[k];
    if c >= 128 {
        return space_len(b, k) == 0;
    }
    if c == 32 || (c >= 9 && c <= 13) || c == 34 || c == 39 {
        return false;
    }
    match class {
        Rest::Query => c != 38 && c != 60 && c != 62 && c != 35,
        Rest::Value => c != 44 && c != 59 && c != 38,
        Rest::Segment => c != 92 && c != 47 && c != 96 && c != 41,
    }
}

// `[^...]*` from `k` (greedy): the end of the run
fn rest_end(b: &[u8], k: usize, class: Rest) -> usize {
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

// ---------------------------------------------------------------- the cookie rule (first pass)
// (?<![\w.-])((?:set-)?cookie:[ \t]*)[^\r\n]* with /i -> `$1REDACTED`: the rest of the line after the header name and
// its blanks (it may be empty). With `set-` there but no `cookie:` after it, nothing else can match at `i`.
fn match_cookie(b: &[u8], i: usize) -> Option<Hit> {
    let c = b[i] | 32;
    if c != 99 && c != 115 {
        return None;
    }
    if i > 0 && in_class(b[i - 1], Class::Name) {
        return None;
    }
    let mut word = i;
    if fold_at(b, i, b"set-") {
        word = i + 4;
    }
    if !fold_at(b, word, b"cookie:") {
        return None;
    }
    let mut keep = word + 7;
    while keep < b.len() && (b[keep] == 32 || b[keep] == 9) {
        keep += 1;
    }
    let mut end = keep;
    while end < b.len() && b[end] != 13 && b[end] != 10 {
        end += 1;
    }
    Some(Hit { end, keep })
}

// ---------------------------------------------------------------- the secret list (replacement REDACTED)
// \b(?:sk|rk|pk)-(?:ant-|proj-|live-|test-)?[A-Za-z0-9_-]{16,}: the optional prefix is made of class chars, so the
// match is the whole class run after `sk-`, at least 16 long, with or without it
fn match_sk(b: &[u8], i: usize) -> Option<usize> {
    let c = b[i];
    if (c != 115 && c != 114 && c != 112) || !same_at(b, i + 1, b"k-") || !boundary(b, i) {
        return None;
    }
    let e = run_end(b, i + 3, Class::Key);
    if e - (i + 3) >= 16 { Some(e) } else { None }
}

// \bxai-[A-Za-z0-9_-]{16,}
fn match_xai(b: &[u8], i: usize) -> Option<usize> {
    if b[i] != 120 || !same_at(b, i, b"xai-") || !boundary(b, i) {
        return None;
    }
    let e = run_end(b, i + 4, Class::Key);
    if e - (i + 4) >= 16 { Some(e) } else { None }
}

// \bgh[pousr]_[A-Za-z0-9]{20,}
fn match_gh(b: &[u8], i: usize) -> Option<usize> {
    if b[i] != 103 || !same_at(b, i, b"gh") || i + 3 >= b.len() || !boundary(b, i) {
        return None;
    }
    let c = b[i + 2];
    if (c != 112 && c != 111 && c != 117 && c != 115 && c != 114) || b[i + 3] != 95 {
        return None;
    }
    let e = run_end(b, i + 4, Class::Alnum);
    if e - (i + 4) >= 20 { Some(e) } else { None }
}

// \bgithub_pat_[A-Za-z0-9_]{20,}
fn match_pat(b: &[u8], i: usize) -> Option<usize> {
    if b[i] != 103 || !same_at(b, i, b"github_pat_") || !boundary(b, i) {
        return None;
    }
    let e = run_end(b, i + 11, Class::Word);
    if e - (i + 11) >= 20 { Some(e) } else { None }
}

// \bAKIA[0-9A-Z]{16}\b: exactly 16, then a word boundary
fn match_akia(b: &[u8], i: usize) -> Option<usize> {
    if b[i] != 65 || !same_at(b, i, b"AKIA") || i + 20 > b.len() || !boundary(b, i) {
        return None;
    }
    let mut k = i + 4;
    while k < i + 20 {
        if !in_class(b[k], Class::UpperDigit) {
            return None;
        }
        k += 1;
    }
    if boundary(b, i + 20) { Some(i + 20) } else { None }
}

// \bAIza[0-9A-Za-z_-]{30,}
fn match_aiza(b: &[u8], i: usize) -> Option<usize> {
    if b[i] != 65 || !same_at(b, i, b"AIza") || !boundary(b, i) {
        return None;
    }
    let e = run_end(b, i + 4, Class::Key);
    if e - (i + 4) >= 30 { Some(e) } else { None }
}

// \beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}: `.` is not a class char, so each run is maximal
fn match_jwt(b: &[u8], i: usize) -> Option<usize> {
    if b[i] != 101 || !same_at(b, i, b"eyJ") || !boundary(b, i) {
        return None;
    }
    let e1 = run_end(b, i + 3, Class::Key);
    if e1 - (i + 3) < 8 || e1 >= b.len() || b[e1] != 46 {
        return None;
    }
    let e2 = run_end(b, e1 + 1, Class::Key);
    if e2 - (e1 + 1) < 8 || e2 >= b.len() || b[e2] != 46 {
        return None;
    }
    let e3 = run_end(b, e2 + 1, Class::Key);
    if e3 - (e2 + 1) >= 8 { Some(e3) } else { None }
}

// \b[0-9a-f]{32,}\b with /i: a shorter run would end before a hex char (no boundary), so only the whole run counts
fn match_hex(b: &[u8], i: usize) -> Option<usize> {
    if !in_class(b[i], Class::Hex) || !boundary(b, i) {
        return None;
    }
    let e = run_end(b, i, Class::Hex);
    if e - i >= 32 && boundary(b, e) { Some(e) } else { None }
}

// ---------------------------------------------------------------- the rules with kept groups
// \b(Bearer|Basic)\s+[A-Za-z0-9._~+/=-]{8,} with /i -> `$1 REDACTED`; the class has no white space, so both runs
// are maximal. The kept text is $1.
fn match_bearer(b: &[u8], i: usize) -> Option<Hit> {
    if (b[i] | 32) != 98 || !boundary(b, i) {
        return None;
    }
    let mut g = i + 6;
    if !fold_at(b, i, b"bearer") {
        if !fold_at(b, i, b"basic") {
            return None;
        }
        g = i + 5;
    }
    let k = skip_space(b, g);
    if k == g {
        return None;
    }
    let e = run_end(b, k, Class::Bearer);
    if e - k >= 8 { Some(Hit { end: e, keep: g }) } else { None }
}

// ([?&](?:token|...|password)=)[^&\s"'<>#]+ with /i -> `$1REDACTED`: `$1` is the name with its `=` (one name at
// most is followed by `=`, so the order of the tests does not matter). The kept text is $1.
fn match_query(b: &[u8], i: usize) -> Option<Hit> {
    if b[i] != 63 && b[i] != 38 {
        return None;
    }
    let at = i + 1;
    let g;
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
    } else {
        return None;
    }
    let e = rest_end(b, g, Rest::Query);
    if e > g { Some(Hit { end: e, keep: g }) } else { None }
}

// One keyword of the name rule at `at`: token|secret|password|passwd|api[_-]?key|access[_-]?key|private[_-]?key
fn keyword_at(b: &[u8], at: usize) -> bool {
    if fold_at(b, at, b"token") || fold_at(b, at, b"secret") || fold_at(b, at, b"passwd") || fold_at(b, at, b"password") {
        return true;
    }
    let k;
    if fold_at(b, at, b"api") {
        k = at + 3;
    } else if fold_at(b, at, b"access") {
        k = at + 6;
    } else if fold_at(b, at, b"private") {
        k = at + 7;
    } else {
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
// fixed by its first char. The kept text is $1$2.
fn match_name(b: &[u8], i: usize) -> Option<Hit> {
    let n = b.len();
    if !in_class(b[i], Class::Name) || !boundary(b, i) {
        return None;
    }
    let e1 = run_end(b, i, Class::Name);
    let mut p = i;
    while p < e1 && !keyword_at(b, p) {
        p += 1;
    }
    if p >= e1 {
        return None;
    }
    let mut k = skip_space(b, e1);
    if k < n && (b[k] == 34 || b[k] == 39) {
        k = skip_space(b, k + 1);
    }
    if k >= n || (b[k] != 58 && b[k] != 61) {
        return None;
    }
    let g = skip_space(b, k + 1);
    if g >= n {
        return None;
    }
    let c = b[g];
    if c == 34 || c == 39 {
        let mut q = g + 1;
        while q < n && b[q] != c && b[q] != 10 {
            q += 1;
        }
        if q < n && b[q] == c {
            return Some(Hit { end: q + 1, keep: g });
        }
        return None;
    }
    let e = rest_end(b, g, Rest::Value);
    if e > g { Some(Hit { end: e, keep: g }) } else { None }
}

// ---------------------------------------------------------------- email and paths
// [A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}: `@` ends the local run; the domain run gives back chars until a
// `.` (not its first char) is followed by two letters or more (the last such `.` wins)
fn match_email(b: &[u8], i: usize) -> Option<usize> {
    let n = b.len();
    if !in_class(b[i], Class::Local) {
        return None;
    }
    let e1 = run_end(b, i, Class::Local);
    if e1 >= n || b[e1] != 64 {
        return None;
    }
    let d = e1 + 1;
    let de = run_end(b, d, Class::Domain);
    let mut p = de;
    while p > d + 1 {
        p -= 1;
        if b[p] == 46 {
            let le = run_end(b, p + 1, Class::Alpha);
            if le - (p + 1) >= 2 {
                return Some(le);
            }
        }
    }
    None
}

// `home` (regex-escaped, so literal) followed by no [A-Za-z0-9._-]
fn match_home(b: &[u8], i: usize, h: &[u8]) -> Option<usize> {
    let e = i + h.len();
    if b[i] != h[0] || !same_at(b, i, h) {
        return None;
    }
    if e < b.len() && in_class(b[e], Class::Name) {
        return None;
    }
    Some(e)
}

// (?:\/Users|\/home|\b[A-Za-z]:\\Users)[\\/][^\\/\s"'`)]+
fn match_users(b: &[u8], i: usize) -> Option<usize> {
    let n = b.len();
    let c = b[i];
    let k;
    if c == 47 && same_at(b, i, b"/Users") {
        k = i + 6;
    } else if c == 47 && same_at(b, i, b"/home") {
        k = i + 5;
    } else if is_alpha(c) && same_at(b, i + 1, b":\\Users") && boundary(b, i) {
        k = i + 8;
    } else {
        return None;
    }
    if k >= n || (b[k] != 92 && b[k] != 47) {
        return None;
    }
    let e = rest_end(b, k + 1, Rest::Segment);
    if e > k + 1 { Some(e) } else { None }
}

// ---------------------------------------------------------------- the replace loop
// A match with nothing kept
fn whole(i: usize, end: Option<usize>) -> Option<Hit> {
    match end {
        Some(end) => Some(Hit { end, keep: i }),
        None => None,
    }
}

// The match of `rule` at `i` (a match is never empty)
fn match_at(b: &[u8], i: usize, rule: Rule, home: &[u8]) -> Option<Hit> {
    match rule {
        Rule::Cookie => match_cookie(b, i),
        Rule::Sk => whole(i, match_sk(b, i)),
        Rule::Xai => whole(i, match_xai(b, i)),
        Rule::Gh => whole(i, match_gh(b, i)),
        Rule::Pat => whole(i, match_pat(b, i)),
        Rule::Akia => whole(i, match_akia(b, i)),
        Rule::Aiza => whole(i, match_aiza(b, i)),
        Rule::Jwt => whole(i, match_jwt(b, i)),
        Rule::Hex => whole(i, match_hex(b, i)),
        Rule::Bearer => match_bearer(b, i),
        Rule::Query => match_query(b, i),
        Rule::Name => match_name(b, i),
        Rule::Email => whole(i, match_email(b, i)),
        Rule::Home => whole(i, match_home(b, i, home)),
        Rule::Users => whole(i, match_users(b, i)),
    }
}

// value.replace(pattern, ...) with a global regex: every match from left to right, the search going on after it;
// each match counts once in its rule's counter.
fn replace_all(t: &str, rule: Rule, home: &str, c: &mut Redactions) -> String {
    let b = t.as_bytes();
    let mut out = String::with_capacity(t.len());
    let mut count: usize = 0;
    let mut run = 0;
    let mut i = 0;
    while i < b.len() {
        let Some(hit) = match_at(b, i, rule, home.as_bytes()) else {
            i += 1;
            continue;
        };
        out.push_str(&t[run..i]);
        match rule {
            Rule::Cookie | Rule::Query | Rule::Name => {
                out.push_str(&t[i..hit.keep]);
                out.push_str("<redacted>");
            }
            Rule::Bearer => {
                out.push_str(&t[i..hit.keep]);
                out.push_str(" <redacted>");
            }
            Rule::Email => out.push_str("<email>"),
            Rule::Home => out.push_str("~"),
            Rule::Users => out.push_str("<home>"),
            _ => out.push_str("<redacted>"),
        }
        count += 1;
        i = hit.end;
        run = hit.end;
    }
    out.push_str(&t[run..]);
    match rule {
        Rule::Email => c.emails += count as i64,
        Rule::Home | Rule::Users => c.paths += count as i64,
        _ => c.secrets += count as i64,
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
pub fn redact(text: &str, home: &str) -> Redacted {
    let mut c = Redactions { secrets: 0, emails: 0, paths: 0 };
    let mut value = replace_all(text, Rule::Cookie, home, &mut c);
    value = replace_all(&value, Rule::Sk, home, &mut c);
    value = replace_all(&value, Rule::Xai, home, &mut c);
    value = replace_all(&value, Rule::Gh, home, &mut c);
    value = replace_all(&value, Rule::Pat, home, &mut c);
    value = replace_all(&value, Rule::Akia, home, &mut c);
    value = replace_all(&value, Rule::Aiza, home, &mut c);
    value = replace_all(&value, Rule::Jwt, home, &mut c);
    value = replace_all(&value, Rule::Hex, home, &mut c);
    value = replace_all(&value, Rule::Bearer, home, &mut c);
    value = replace_all(&value, Rule::Query, home, &mut c);
    value = replace_all(&value, Rule::Name, home, &mut c);
    value = replace_all(&value, Rule::Email, home, &mut c);
    if units_over_one(home.as_bytes()) {
        value = replace_all(&value, Rule::Home, home, &mut c);
        let slash = slash_home(home);
        if !same_at(slash.as_bytes(), 0, home.as_bytes()) {
            value = replace_all(&value, Rule::Home, &slash, &mut c);
        }
    }
    let out = replace_all(&value, Rule::Users, home, &mut c);
    Redacted { text: out, redactions: c }
}

use std::collections::HashSet;

const TEXT_LIMIT: usize = 1073741824;


// Share draft pieces at Lair fc7754176.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ImageMime { Png, Jpeg, Gif, Webp }

pub struct TurnInput { pub id: String, pub completed: bool }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TurnStatus { Included, NotCompleted, Limit }

pub struct TurnRow { pub index: usize, pub status: TurnStatus }

pub struct FileInput { pub turn_id: String, pub path: String }
pub struct FileChange { pub path: String, pub deleted: bool }

pub enum Gate { Accept, FileLimit, OtherTurn, Foreign, NotResult, Outside, ImageSize, TextSize, Kind, TotalLimit }

pub fn share_turn_limit() -> usize { 100 }
pub fn share_file_limit() -> usize { 20 }
pub fn share_text_bytes() -> usize { 524288 }
pub fn share_image_bytes() -> usize { 2097152 }
pub fn share_total_bytes() -> usize { 8388608 }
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

pub fn image_mime(ext: &str) -> Option<ImageMime> {
    if ext == "png" { return Some(ImageMime::Png); }
    if ext == "jpg" || ext == "jpeg" { return Some(ImageMime::Jpeg); }
    if ext == "gif" { return Some(ImageMime::Gif); }
    if ext == "webp" { return Some(ImageMime::Webp); }
    None
}

pub fn pick_turns(wanted: &[String], turns: &[TurnInput]) -> Vec<TurnRow> {
    let mut selected = HashSet::new();
    let mut j = 0;
    while j < wanted.len() {
        selected.insert(wanted[j].as_str());
        j += 1;
    }
    let mut out = Vec::new();
    let mut included = 0;
    let mut i = 0;
    while i < turns.len() {
        let turn = &turns[i];
        if selected.contains(turn.id.as_str()) {
            let mut status = TurnStatus::Included;
            if !turn.completed {
                status = TurnStatus::NotCompleted;
            } else if included >= share_turn_limit() {
                status = TurnStatus::Limit;
            } else {
                included += 1;
            }
            out.push(TurnRow { index: i, status });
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
    if line.len() > TEXT_LIMIT { return String::with_capacity(0); }
    redact(line, home).text
}

fn line_counts(line: &str, home: &str) -> Redactions {
    if line.len() > TEXT_LIMIT { return Redactions { secrets: 0, emails: 0, paths: 0 }; }
    redact(line, home).redactions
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

pub fn scan_prompt(prompt: &str, engine: &str, model: &str, home: &str) -> Redacted {
    let mut prompt = redact(prompt, home);
    let engine = redact(engine, home);
    let model = redact(model, home);
    let extra = add_counts(engine.redactions, model.redactions);
    prompt.redactions = add_counts(prompt.redactions, extra);
    prompt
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
        if line.len() <= TEXT_LIMIT { out.push_str(line); }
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
    if turn_id.len() <= TEXT_LIMIT && path.len() <= TEXT_LIMIT {
        key = String::with_capacity(turn_id.len() + 1 + path.len());
        key.push_str(turn_id);
        key.push('\0');
        key.push_str(path);
    }
    key
}

pub fn first_files(files: &[FileInput]) -> Vec<usize> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut i = 0;
    while i < files.len() {
        let file = &files[i];
        let key = file_key(&file.turn_id, &file.path);
        if !seen.contains(&key) {
            seen.insert(key);
            out.push(i);
        }
        i += 1;
    }
    out
}

pub fn find_turn(included_ids: &[String], id: &str) -> Option<usize> {
    let mut i = 0;
    while i < included_ids.len() {
        if included_ids[i] == id { return Some(i); }
        i += 1;
    }
    None
}

fn live_result(path: &str, files: &[FileChange]) -> bool {
    let mut i = 0;
    while i < files.len() {
        let file = &files[i];
        if !file.deleted && file.path == path { return true; }
        i += 1;
    }
    false
}

pub fn in_result(path: &str, result_paths: &[String], changes: &[FileChange], checkpoint: &[FileChange]) -> bool {
    let found = find_turn(result_paths, path);
    match found {
        Some(_) => { return true; }
        None => {},
    }
    live_result(path, changes) || live_result(path, checkpoint)
}

pub fn pre_gate(counted: usize, turn_index: Option<usize>, foreign: bool, in_result: bool, has_spot: bool) -> Gate {
    if counted >= share_file_limit() { return Gate::FileLimit; }
    match turn_index {
        Some(_) => {},
        None => { return Gate::OtherTurn; },
    }
    if foreign { return Gate::Foreign; }
    if !in_result { return Gate::NotResult; }
    if !has_spot { return Gate::Outside; }
    Gate::Accept
}

pub fn body_gate(is_image: bool, byte_len: usize, has_nul: bool, utf8_ok: bool) -> Gate {
    if is_image {
        if byte_len > share_image_bytes() { return Gate::ImageSize; }
    } else {
        if byte_len > share_text_bytes() { return Gate::TextSize; }
        if has_nul || !utf8_ok { return Gate::Kind; }
    }
    Gate::Accept
}

pub fn total_gate(size: usize, raw_size: usize, grow: usize, raw_grow: usize) -> Gate {
    if size + grow > share_total_bytes() || raw_size + raw_grow > share_total_bytes() { return Gate::TotalLimit; }
    Gate::Accept
}
