// LMAP-AED: Lair fc7754176 src/backend/runtime-log.ts and its provider and diagnostic callees.
#![allow(dead_code)]

// Provider pieces from keyredact (Pruv f0d1bbed).
const MAX_TEXT: usize = 1073741824;

pub struct Forms {
    pub forms: Vec<String>,
    pub escaped: Vec<String>,
}

// one [start, end) byte run to mask
pub struct Run {
    pub start: usize,
    pub end: usize,
}

// MAX_REDACTED_VALUE (l16)
pub fn max_redacted_value() -> usize {
    16384
}

// REDACTED (l27)
pub fn provider_redacted() -> &'static str {
    "<redacted>"
}

// UTF-16 units of one UTF-8 byte: 4-byte lead 2, other lead 1, continuation 0
fn byte_units(c: u8) -> usize {
    if c >= 240 {
        2
    } else if c < 128 || c >= 192 {
        1
    } else {
        0
    }
}

// text.length in UTF-16 units
fn units_of(text: &str) -> usize {
    let b = text.as_bytes();
    let mut n: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        n += byte_units(c);
        k += 1;
    }
    n
}

// /[\r\n\u0000]/.test(t)
fn has_break(t: &str) -> bool {
    let b = t.as_bytes();
    let mut i: usize = 0;
    while i < b.len() {
        let c = b[i];
        if c == 13 || c == 10 || c == 0 {
            return true;
        }
        i += 1;
    }
    false
}

fn is_ws(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

fn trim_lo(t: &str) -> usize {
    let b = t.as_bytes();
    let mut i: usize = 0;
    while i < b.len() {
        let c = b[i];
        if !is_ws(c) {
            break;
        }
        i += 1;
    }
    i
}

fn trim_hi(t: &str, lo: usize) -> usize {
    let b = t.as_bytes();
    let mut i: usize = b.len();
    while i > lo {
        let c = b[i - 1];
        if !is_ws(c) {
            break;
        }
        i -= 1;
    }
    i
}

// out += t[a..b] (a and b are always char boundaries: the cuts are at ASCII bytes or run ends)
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) && out.len() + (b - a) <= MAX_TEXT {
        out.push_str(&t[a..b]);
    }
    out
}

fn hex_digit(d: u8) -> u8 {
    if d < 10 {
        return 48 + d;
    }
    87 + d
}

// JSON.stringify(value).slice(1, -1): `"` `\` and the controls below 0x20 are escaped; the rest is copied
fn json_escaped(value: &str) -> String {
    let v = value.as_bytes();
    let mut out = String::with_capacity(v.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < v.len() {
        let c = v[i];
        if c == 34 || c == 92 || c < 32 {
            out = push_span(out, value, from, i);
            out.push('\\');
            if c == 34 || c == 92 {
                out.push(c as char);
            } else if c == 8 {
                out.push('b');
            } else if c == 9 {
                out.push('t');
            } else if c == 10 {
                out.push('n');
            } else if c == 12 {
                out.push('f');
            } else if c == 13 {
                out.push('r');
            } else {
                out.push_str("u00");
                out.push(hex_digit(c / 16) as char);
                out.push(hex_digit(c % 16) as char);
            }
            from = i + 1;
        }
        i += 1;
    }
    push_span(out, value, from, v.len())
}

// everKeys.has(value)
fn has_form(known: &[String], value: &str) -> bool {
    let mut i: usize = 0;
    while i < known.len() {
        if known[i] == value {
            return true;
        }
        i += 1;
    }
    false
}

// addRedacted (l182); true when an escaped form was added
fn add_redacted(f: &mut Forms, value: &str) -> bool {
    f.forms.push(value.to_string());
    let escaped = json_escaped(value);
    if escaped != value {
        f.escaped.push(escaped);
        return true;
    }
    false
}

// the trimmed branch of rememberRedacted (l179): add it when it is >= 4 UTF-16 units and not known
fn add_trimmed(f: &mut Forms, trimmed: &str, known: &[String]) -> bool {
    if units_of(trimmed) >= 4 && !has_form(known, trimmed) {
        return add_redacted(f, trimmed);
    }
    false
}

// rememberRedacted (l176) over known = everKeys: the forms and escaped forms it adds
pub fn redacted_forms(value: &str, known: &[String]) -> Forms {
    let mut f = Forms { forms: Vec::new(), escaped: Vec::new() };
    if has_form(known, value) {
        return f;
    }
    let _added = add_redacted(&mut f, value);
    let lo = trim_lo(value);
    let hi = trim_hi(value, lo);
    if (lo > 0 || hi < value.len()) && value.is_char_boundary(lo) && value.is_char_boundary(hi) {
        let _more = add_trimmed(&mut f, &value[lo..hi], known);
    }
    f
}

// the guard of registerRedactedValue (l216)
pub fn redactable_value(value: &str) -> bool {
    let n = units_of(value);
    n >= 4 && n <= max_redacted_value() && !has_break(value)
}

// text.indexOf(form, from) over bytes (form not empty)
fn index_of(text: &[u8], form: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i + form.len() <= text.len() {
        if text[i] == form[0] {
            let mut k: usize = 1;
            while k < form.len() && text[i + k] == form[k] {
                k += 1;
            }
            if k == form.len() {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

// failureTable over the bytes of the pattern; fail[i] is written in order, so a push per i
pub fn failure_table(pattern: &str) -> Vec<usize> {
    let p = pattern.as_bytes();
    let mut fail: Vec<usize> = Vec::with_capacity(p.len());
    if !p.is_empty() {
        fail.push(0);
    }
    let mut k: usize = 0;
    let mut i: usize = 1;
    while i < p.len() {
        while k > 0 && p[i] != p[k] {
            k = fail[k - 1];
        }
        if p[i] == p[k] {
            k += 1;
        }
        fail.push(k);
        i += 1;
    }
    fail
}

// occurrenceRuns: every occurrence (overlapping ones too) of form, touching / overlapping ones merged
fn occurrence_runs(text: &str, form: &str) -> Vec<Run> {
    let t = text.as_bytes();
    let f = form.as_bytes();
    let mut runs: Vec<Run> = Vec::new();
    let Some(first) = index_of(t, f, 0) else { return runs };
    let mut i = first;
    let fail = failure_table(form);
    let mut q: usize = 0;
    let mut open = false;
    let mut begin: usize = 0;
    let mut end: usize = 0;
    while i < t.len() {
        if q == 0 {
            let Some(next) = index_of(t, f, i) else { break };
            i = next;
        }
        while q > 0 && f[q] != t[i] {
            q = fail[q - 1];
        }
        if f[q] == t[i] {
            q += 1;
        }
        i += 1;
        if q == f.len() {
            let start = i - f.len();
            if open && end >= start {
                end = i;
            } else {
                if open {
                    runs.push(Run { start: begin, end });
                }
                open = true;
                begin = start;
                end = i;
            }
            q = fail[q - 1];
        }
    }
    if open {
        runs.push(Run { start: begin, end });
    }
    runs
}

// mergeRunLists: two start-sorted run lists, overlapping or touching runs become one
pub fn merge_run_lists(a: &[Run], b: &[Run]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut x: usize = 0;
    let mut y: usize = 0;
    let mut open = false;
    let mut lo: usize = 0;
    let mut hi: usize = 0;
    while x < a.len() || y < b.len() {
        let start: usize;
        let end: usize;
        if y >= b.len() || (x < a.len() && a[x].start <= b[y].start) {
            start = a[x].start;
            end = a[x].end;
            x += 1;
        } else {
            start = b[y].start;
            end = b[y].end;
            y += 1;
        }
        if open && start <= hi {
            if end > hi {
                hi = end;
            }
        } else {
            if open {
                out.push(Run { start: lo, end: hi });
            }
            open = true;
            lo = start;
            hi = end;
        }
    }
    if open {
        out.push(Run { start: lo, end: hi });
    }
    out
}

// one step of the loop of redactFoundValues: a non-empty form's runs merged into runs
fn form_runs(text: &str, form: &str, mut runs: Vec<Run>) -> Vec<Run> {
    if !form.is_empty() && form.len() <= MAX_TEXT {
        let next = occurrence_runs(text, form);
        if !next.is_empty() {
            if !runs.is_empty() && runs.len() <= MAX_TEXT && next.len() <= MAX_TEXT {
                runs = merge_run_lists(&runs, &next);
            } else {
                runs = next;
            }
        }
    }
    runs
}

fn runs_of(text: &str, forms: &[String], mut runs: Vec<Run>) -> Vec<Run> {
    for form in forms {
        runs = form_runs(text, form, runs);
    }
    runs
}

// replaceRuns
fn replace_runs(text: &str, runs: &[Run], mark: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last: usize = 0;
    for r in runs {
        out = push_span(out, text, last, r.start);
        if out.len() + mark.len() <= MAX_TEXT {
            out.push_str(mark);
        }
        last = r.end;
    }
    push_span(out, text, last, text.len())
}

// redactFoundValues (l307) without the failOf param: the table is built per form (README "tablesOf")
pub fn redact_found_values(text: &str, values: &[String], mark: &str) -> String {
    let runs = runs_of(text, values, Vec::new());
    if runs.is_empty() {
        return text.to_string();
    }
    replace_runs(text, &runs, mark)
}

// redactProviderKeys (l249): keys = everKeys, escaped = everKeysEscaped
pub fn redact_provider_keys(text: &str, keys: &[String], escaped: &[String]) -> String {
    if keys.is_empty() || text.is_empty() {
        return text.to_string();
    }
    let runs = runs_of(text, keys, Vec::new());
    let all = runs_of(text, escaped, runs);
    if all.is_empty() {
        return text.to_string();
    }
    let mark: &str = provider_redacted();
    replace_runs(text, &all, mark)
}

// Diagnostic pieces from diagredact (Pruv f0d1bbed).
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

// Runtime log pieces at Lair fc7754176.
// logText's default `maximum` (l9), a fn (LMAPAL-G2)
pub fn default_maximum() -> usize {
    return 300;
}

// `text.split('\n').find(item => item.trim())?.trim() ?? ''` as byte bounds: the first line whose trimmed text is not
// empty, trimmed. `trim()` is ASCII 9..13 and 32 (KD-1, `is_ws`).
struct Line { start: usize, end: usize }

fn first_line(t: &str) -> Option<Line> {
    let b = t.as_bytes();
    let mut a: usize = 0;
    while a < b.len() {
        let mut e: usize = a;
        while e < b.len() && b[e] != 10 {
            e += 1;
        }
        let mut lo: usize = a;
        while lo < e && is_ws(b[lo]) {
            lo += 1;
        }
        let mut hi: usize = e;
        while hi > lo && is_ws(b[hi - 1]) {
            hi -= 1;
        }
        if lo < hi {
            return Some(Line { start: lo, end: hi });
        }
        a = e + 1;
    }
    return None;
}

// `line.slice(0, maximum)` in UTF-16 units, cut on a code point boundary (KD-3: a pair cut at `maximum` is dropped
// whole): the longest prefix of at most `maximum` units, then `…`
fn cut_line(t: &str, maximum: usize) -> String {
    let b = t.as_bytes();
    let mut n: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        let c = b[i];
        if c >= 240 {
            if n + 2 > maximum {
                break;
            }
            n += 2;
        } else if c < 128 || c >= 192 {
            if n + 1 > maximum {
                break;
            }
            n += 1;
        }
        i += 1;
    }
    let mut cut: usize = 0;
    if t.is_char_boundary(i) {
        cut = i;
    }
    let mut out: String = String::with_capacity(cut + 3);
    out.push_str(&t[..cut]);
    out.push_str("…");
    return out;
}

// logText (l9): keys = everKeys, escaped = everKeysEscaped (keyredact), home = homedir() (diagredact); maximum >= 0
pub fn log_text(text: &str, maximum: usize, keys: &[String], escaped: &[String], home: &str) -> String {
    match first_line(text) {
        Some(line) => return mask_line(&text[line.start..line.end], maximum, keys, escaped, home),
        None => return mask_line("", maximum, keys, escaped, home),
    }
}

fn mask_line(raw: &str, maximum: usize, keys: &[String], escaped: &[String], home: &str) -> String {
    let keyed = redact_provider_keys(raw, keys, escaped);
    if keyed.len() > MAX_TEXT {
        return String::new();
    }
    let line = redact(&keyed, home).text;
    if line.len() > MAX_TEXT {
        return String::new();
    }
    if units_of(&line) <= maximum {
        return line;
    }
    return cut_line(&line, maximum);
}

// EXPECTED_REFUSALS (l17) in Set order; absent past the end
pub fn expected_refusal(i: usize) -> Option<String> {
    if i == 0 {
        return Some("send-cancelled".to_string());
    } else if i == 1 {
        return Some("request-mode".to_string());
    } else if i == 2 {
        return Some("no-workspace".to_string());
    } else if i == 3 {
        return Some("engine-installing".to_string());
    } else if i == 4 {
        return Some("share-claim-changed".to_string());
    } else if i == 5 {
        return Some("pr-head-changed".to_string());
    } else if i == 6 {
        return Some("sync-foreign".to_string());
    } else if i == 7 {
        return Some("engine-off".to_string());
    } else if i == 8 {
        return Some("last-engine".to_string());
    } else if i == 9 {
        return Some("LAIR_DRAFT_CONFLICT".to_string());
    } else if i == 10 {
        return Some("LAIR_NOTE_CONFLICT".to_string());
    } else if i == 11 {
        return Some("LAIR_STALE".to_string());
    } else if i == 12 {
        return Some("LAIR_NOTE_MISSING".to_string());
    } else if i == 13 {
        return Some("rules-conflict".to_string());
    } else if i == 14 {
        return Some("rules-revision-required".to_string());
    } else if i == 15 {
        return Some("folder-missing".to_string());
    } else if i == 16 {
        return Some("reply-image-unavailable".to_string());
    } else if i == 17 {
        return Some("file-missing".to_string());
    } else if i == 18 {
        return Some("project-folders-missing".to_string());
    } else if i == 19 {
        return Some("broad-scope-consent".to_string());
    } else if i == 20 {
        return Some("broad-scope-ai".to_string());
    }
    return None;
}

// EXPECTED_REFUSALS.size
pub fn refusal_count() -> usize {
    return 21;
}

// EXPECTED_REFUSALS.has(code): one compare per table entry in Set order (LMAPBB-G1: no HashSet on rs/llvm; the
// entries are written out because a `-> str` call copies its literal into a String on rs/rust)
fn is_expected(code: &str) -> bool {
    if code == "send-cancelled" {
        return true;
    }
    if code == "request-mode" {
        return true;
    }
    if code == "no-workspace" {
        return true;
    }
    if code == "engine-installing" {
        return true;
    }
    if code == "share-claim-changed" {
        return true;
    }
    if code == "pr-head-changed" {
        return true;
    }
    if code == "sync-foreign" {
        return true;
    }
    if code == "engine-off" {
        return true;
    }
    if code == "last-engine" {
        return true;
    }
    if code == "LAIR_DRAFT_CONFLICT" {
        return true;
    }
    if code == "LAIR_NOTE_CONFLICT" {
        return true;
    }
    if code == "LAIR_STALE" {
        return true;
    }
    if code == "LAIR_NOTE_MISSING" {
        return true;
    }
    if code == "rules-conflict" {
        return true;
    }
    if code == "rules-revision-required" {
        return true;
    }
    if code == "folder-missing" {
        return true;
    }
    if code == "reply-image-unavailable" {
        return true;
    }
    if code == "file-missing" {
        return true;
    }
    if code == "project-folders-missing" {
        return true;
    }
    if code == "broad-scope-consent" {
        return true;
    }
    if code == "broad-scope-ai" {
        return true;
    }
    return false;
}

// /^(LAIR_[A-Z_]+)(?::|$)/.exec(message)?.[1] as the optional byte end of the head
fn lair_head(m: &str) -> Option<usize> {
    let b = m.as_bytes();
    if b.len() < 6 || b[0] != 76 || b[1] != 65 || b[2] != 73 || b[3] != 82 || b[4] != 95 {
        return None;
    }
    let mut i: usize = 5;
    while i < b.len() && ((b[i] >= 65 && b[i] <= 90) || b[i] == 95) {
        i += 1;
    }
    if i > 5 && (i == b.len() || b[i] == 58) {
        return Some(i);
    }
    return None;
}

// refusalCode (l46) over the host-read code, Error flag, message and pending decision.
pub fn refusal_code(code: &Option<String>, is_error: bool, message: &str, pending: bool) -> Option<String> {
    match code {
        Some(value) => {
            if is_expected(value) { return Some(value.to_owned()); }
        }
        None => {}
    }
    if is_error {
        match lair_head(message) {
            Some(end) => {
                let head = &message[..end];
                if is_expected(head) { return Some(head.to_owned()); }
            }
            None => {}
        }
    }
    if pending {
        return Some("receipt-pending".to_owned());
    }
    return None;
}

// a `String` appended as `str` (a `str` parameter takes the `String` by view)
fn push_line(mut out: String, line: &str) -> String {
    out.push_str(line);
    return out;
}

// logRequestFailure (l59), the refusal line: `요청 거절 · ${kind} · ${code}`
pub fn refusal_line(kind: &str, code: &str) -> String {
    let mut out: String = String::with_capacity(kind.len() + code.len() + 20);
    out.push_str("요청 거절 · ");
    out.push_str(kind);
    out.push_str(" · ");
    out.push_str(code);
    return out;
}

// logRequestFailure (l59), the error line: `요청 처리 오류 · ${kind} · ${stack ?? logText(text)}`; `text` is
// `loggable(...)` and `stack` the `error.stack?.replace(...)` result, both made on the host
pub fn error_line(kind: &str, stack: &Option<String>, text: &str, keys: &[String], escaped: &[String], home: &str) -> String {
    let mut out: String = String::with_capacity(kind.len() + 32);
    out.push_str("요청 처리 오류 · ");
    out.push_str(kind);
    out.push_str(" · ");
    match stack {
        Some(value) => { out.push_str(value); }
        None => {
            let line = log_text(text, default_maximum(), keys, escaped, home);
            out = push_line(out, &line);
        }
    }
    return out;
}

// logNotice (l72): `실행부 알림 · ${logText(message)}`
pub fn notice_line(message: &str, keys: &[String], escaped: &[String], home: &str) -> String {
    let line: String = log_text(message, default_maximum(), keys, escaped, home);
    let mut out: String = String::with_capacity(line.len() + 20);
    out.push_str("실행부 알림 · ");
    out = push_line(out, &line);
    return out;
}
