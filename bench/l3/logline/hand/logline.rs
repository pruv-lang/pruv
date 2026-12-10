// LMAP-BI hand Rust (written first): Lair a82308fe src/backend/runtime-log.ts, the log line texts. `logText` (9),
// `EXPECTED_REFUSALS` (17) as a fixed-table fn + linear find (LMAPBB-G1), `refusalCode` (46) as per-field entries
// over host-read params, the line texts of `logRequestFailure` (59) and `logNotice` (72); `console.*` stays on the
// host. The callees are copied unchanged from main bench/l3/keyredact (`redact_provider_keys`, with its private fns)
// and bench/l3/diagredact (`redact_text`, with its private fns); the one edit is keyredact's `redacted` renamed
// `provider_redacted` (diagnostics' `redacted` mark has the name in the same module). The fns are in the same order
// as root.pruv (run.py checks the names). README.md has the rows.
#![allow(dead_code)]

// ================================================================ copied from bench/l3/keyredact/hand/keyredact.rs

const MAX_TEXT: i64 = 1073741824;

pub struct Forms {
    pub forms: Vec<String>,
    pub escaped: Vec<String>,
}

// MAX_REDACTED_VALUE (l16)
pub fn max_redacted_value() -> i64 {
    return 16 * 1024;
}

// REDACTED (l27)
pub fn provider_redacted() -> &'static str {
    return "<redacted>";
}

// UTF-16 length of UTF-8 text
fn units(t: &str) -> i64 {
    let t = t.as_bytes();
    let mut n: i64 = 0;
    let mut i: usize = 0;
    while i < t.len() {
        let b = t[i];
        if b >= 240 {
            n = n + 2;
        } else if b < 128 || b >= 192 {
            n = n + 1;
        }
        i = i + 1;
    }
    return n;
}

// /[\r\n\u0000]/.test(t)
fn has_break(t: &str) -> bool {
    let t = t.as_bytes();
    let mut i: usize = 0;
    while i < t.len() {
        let b = t[i];
        if b == 13 || b == 10 || b == 0 {
            return true;
        }
        i = i + 1;
    }
    return false;
}

fn is_ws(b: u8) -> bool {
    return b == 32 || (b >= 9 && b <= 13);
}

fn trim_lo(t: &str) -> usize {
    let b = t.as_bytes();
    let mut i: usize = 0;
    while i < b.len() && is_ws(b[i]) {
        i = i + 1;
    }
    return i;
}

fn trim_hi(t: &str, lo: usize) -> usize {
    let b = t.as_bytes();
    let mut i: usize = b.len();
    while i > lo && is_ws(b[i - 1]) {
        i = i - 1;
    }
    return i;
}

// out += t[a..b] (a and b are always char boundaries: the cuts are at ASCII bytes or run ends)
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) && (out.len() + (b - a)) as i64 <= MAX_TEXT {
        out.push_str(&t[a..b]);
    }
    return out;
}

fn hex_digit(d: u8) -> char {
    if d < 10 {
        return (48 + d) as char;
    }
    return (87 + d) as char;
}

// JSON.stringify(value).slice(1, -1): `"` `\` and the controls below 0x20 are escaped; the rest is copied
fn json_escaped(value: &str) -> String {
    let v = value.as_bytes();
    let mut out = String::with_capacity(v.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < v.len() {
        let b = v[i];
        if b == 34 || b == 92 || b < 32 {
            out = push_span(out, value, from, i);
            out.push('\\');
            if b == 34 || b == 92 {
                out.push(b as char);
            } else if b == 8 {
                out.push('b');
            } else if b == 9 {
                out.push('t');
            } else if b == 10 {
                out.push('n');
            } else if b == 12 {
                out.push('f');
            } else if b == 13 {
                out.push('r');
            } else {
                out.push_str("u00");
                out.push(hex_digit(b / 16));
                out.push(hex_digit(b % 16));
            }
            from = i + 1;
        }
        i = i + 1;
    }
    return push_span(out, value, from, v.len());
}

// everKeys.has(value)
fn has_form(known: &[String], value: &str) -> bool {
    let mut i: usize = 0;
    while i < known.len() {
        if known[i] == value {
            return true;
        }
        i = i + 1;
    }
    return false;
}

// addRedacted (l182); returns 1 when an escaped form was added
fn add_redacted(f: &mut Forms, value: &str) -> i64 {
    f.forms.push(value.to_string());
    let escaped = json_escaped(value);
    if escaped != value {
        f.escaped.push(escaped);
        return 1;
    }
    return 0;
}

// the trimmed branch of rememberRedacted (l179): add it when it is >= 4 UTF-16 units and not known
fn add_trimmed(f: &mut Forms, trimmed: &str, known: &[String]) -> i64 {
    if units(trimmed) >= 4 && !has_form(known, trimmed) {
        return add_redacted(f, trimmed);
    }
    return 0;
}

// rememberRedacted (l176) over known = everKeys
fn redacted_forms(value: &str, known: &[String]) -> Forms {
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
    return f;
}

pub fn redacted_new_forms(value: &str, known: &[String]) -> Vec<String> {
    let f = redacted_forms(value, known);
    return f.forms;
}

pub fn redacted_new_escaped(value: &str, known: &[String]) -> Vec<String> {
    let f = redacted_forms(value, known);
    return f.escaped;
}

// the guard of registerRedactedValue (l214)
pub fn redactable_value(value: &str) -> bool {
    let n = units(value);
    return n >= 4 && n <= max_redacted_value() && !has_break(value);
}

// text.indexOf(form, from) over bytes (form not empty)
fn index_of(text: &[u8], form: &[u8], from: usize) -> i64 {
    let first = form[0];
    let mut i: usize = from;
    while i + form.len() <= text.len() {
        if text[i] == first {
            let mut k: usize = 1;
            while k < form.len() && text[i + k] == form[k] {
                k = k + 1;
            }
            if k == form.len() {
                return i as i64;
            }
        }
        i = i + 1;
    }
    return -1;
}

// failureTable (l321) over the bytes of the pattern; fail[i] is written in order, so a push per i
pub fn failure_table(pattern: &str) -> Vec<i64> {
    let p = pattern.as_bytes();
    let mut fail: Vec<i64> = Vec::new();
    fail.reserve(p.len());
    if p.len() > 0 {
        fail.push(0);
    }
    let mut k: usize = 0;
    let mut i: usize = 1;
    while i < p.len() {
        while k > 0 && p[i] != p[k] {
            k = fail[k - 1] as usize;
        }
        if p[i] == p[k] {
            k = k + 1;
        }
        fail.push(k as i64);
        i = i + 1;
    }
    return fail;
}

// occurrenceRuns (l249): every occurrence (overlapping ones too) of form, touching / overlapping ones merged
fn occurrence_runs(text: &str, form: &str) -> Vec<i64> {
    let t = text.as_bytes();
    let f = form.as_bytes();
    let mut runs: Vec<i64> = Vec::new();
    let first = index_of(t, f, 0);
    if first < 0 {
        return runs;
    }
    let mut i: usize = first as usize;
    let fail = failure_table(form);
    let mut q: usize = 0;
    let mut open = false;
    let mut begin: i64 = 0;
    let mut end: i64 = 0;
    while i < t.len() {
        if q == 0 {
            let next = index_of(t, f, i);
            if next < 0 {
                break;
            }
            i = next as usize;
        }
        let c = t[i];
        while q > 0 && f[q] != c {
            q = fail[q - 1] as usize;
        }
        if f[q] == c {
            q = q + 1;
        }
        i = i + 1;
        if q == f.len() {
            let start = (i - f.len()) as i64;
            if open && end >= start {
                end = i as i64;
            } else {
                if open {
                    runs.push(begin);
                    runs.push(end);
                }
                open = true;
                begin = start;
                end = i as i64;
            }
            q = fail[q - 1] as usize;
        }
    }
    if open {
        runs.push(begin);
        runs.push(end);
    }
    return runs;
}

// mergeRunLists (l277); a and b are even-length start-sorted run lists
pub fn merge_run_lists(a: &[i64], b: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut x: usize = 0;
    let mut y: usize = 0;
    let mut open = false;
    let mut lo: i64 = 0;
    let mut hi: i64 = 0;
    while x < a.len() || y < b.len() {
        let start: i64;
        let end: i64;
        if y >= b.len() || (x < a.len() && a[x] <= b[y]) {
            start = a[x];
            end = a[x + 1];
            x = x + 2;
        } else {
            start = b[y];
            end = b[y + 1];
            y = y + 2;
        }
        if open && start <= hi {
            if end > hi {
                hi = end;
            }
        } else {
            if open {
                out.push(lo);
                out.push(hi);
            }
            open = true;
            lo = start;
            hi = end;
        }
    }
    if open {
        out.push(lo);
        out.push(hi);
    }
    return out;
}

// one step of the loop of redactFoundValues (l300..305): a non-empty form's runs merged into runs
fn form_runs(text: &str, form: &str, mut runs: Vec<i64>) -> Vec<i64> {
    if form.len() > 0 && form.len() as i64 <= MAX_TEXT {
        let next = occurrence_runs(text, form);
        if next.len() > 0 {
            if runs.len() > 0 && runs.len() as i64 <= MAX_TEXT && next.len() as i64 <= MAX_TEXT {
                runs = merge_run_lists(&runs, &next);
            } else {
                runs = next;
            }
        }
    }
    return runs;
}

// the loop of redactFoundValues (l297): the runs of every form merged into runs
fn runs_of(text: &str, forms: &[String], mut runs: Vec<i64>) -> Vec<i64> {
    let mut k: usize = 0;
    while k < forms.len() {
        runs = form_runs(text, &forms[k], runs);
        k = k + 1;
    }
    return runs;
}

// replaceRuns (l310)
fn replace_runs(text: &str, runs: &[i64], mark: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last: usize = 0;
    let mut k: usize = 0;
    while k + 1 < runs.len() {
        out = push_span(out, text, last, runs[k] as usize);
        if (out.len() + mark.len()) as i64 <= MAX_TEXT {
            out.push_str(mark);
        }
        last = runs[k + 1] as usize;
        k = k + 2;
    }
    return push_span(out, text, last, text.len());
}

// redactFoundValues (l297) without the failOf param: the table is built per form (README "tablesOf")
pub fn redact_found_values(text: &str, values: &[String], mark: &str) -> String {
    let runs = runs_of(text, values, Vec::new());
    if runs.len() == 0 {
        return text.to_string();
    }
    return replace_runs(text, &runs, mark);
}

// redactProviderKeys (l239): keys = everKeys, escaped = everKeysEscaped
pub fn redact_provider_keys(text: &str, keys: &[String], escaped: &[String]) -> String {
    if keys.len() == 0 || text.len() == 0 {
        return text.to_string();
    }
    let runs = runs_of(text, keys, Vec::new());
    let all = runs_of(text, escaped, runs);
    if all.len() == 0 {
        return text.to_string();
    }
    let mark: &str = provider_redacted();
    return replace_runs(text, &all, mark);
}

// ================================================================ copied from bench/l3/diagredact as of Pruv 396c5c76 (LMAP-AZ form, Lair 5a1b2e62); diagredact moved to dc75b4738 in LMAP-AAB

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

// ================================================================ runtime-log.ts (LMAP-BI)
// logText's default `maximum` (l9), a fn (LMAPAL-G2)
pub fn default_maximum() -> i64 {
    return 300;
}

// `text.split('\n').find(item => item.trim())?.trim() ?? ''` as byte bounds: the first line whose trimmed text is not
// empty, trimmed, else (0, 0). `trim()` is ASCII 9..13 and 32 (KD-1, `is_ws`).
fn first_line(t: &str) -> (usize, usize) {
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
            return (lo, hi);
        }
        a = e + 1;
    }
    return (0, 0);
}

// `line.slice(0, maximum)` in UTF-16 units, cut on a code point boundary (KD-3: a pair cut at `maximum` is dropped
// whole): the longest prefix of at most `maximum` units, then `…`
fn cut_line(t: &str, maximum: i64) -> String {
    let b = t.as_bytes();
    let mut n: i64 = 0;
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
pub fn log_text(text: &str, maximum: i64, keys: &[String], escaped: &[String], home: &str) -> String {
    let (lo, hi) = first_line(text);
    if !(text.is_char_boundary(lo) && text.is_char_boundary(hi)) {
        return String::new();
    }
    let keyed: String = redact_provider_keys(&text[lo..hi], keys, escaped);
    if keyed.len() as i64 > MAX_TEXT {
        return String::new();
    }
    let line: String = redact_text(&keyed, home);
    if line.len() as i64 > MAX_TEXT {
        return String::new();
    }
    if units(&line) <= maximum {
        return line;
    }
    return cut_line(&line, maximum);
}

// EXPECTED_REFUSALS (l17) in Set order; "" past the end
pub fn expected_refusal(i: i64) -> &'static str {
    if i == 0 {
        return "send-cancelled";
    } else if i == 1 {
        return "request-mode";
    } else if i == 2 {
        return "no-workspace";
    } else if i == 3 {
        return "engine-installing";
    } else if i == 4 {
        return "share-claim-changed";
    } else if i == 5 {
        return "pr-head-changed";
    } else if i == 6 {
        return "sync-foreign";
    } else if i == 7 {
        return "engine-off";
    } else if i == 8 {
        return "last-engine";
    } else if i == 9 {
        return "LAIR_DRAFT_CONFLICT";
    } else if i == 10 {
        return "LAIR_NOTE_CONFLICT";
    } else if i == 11 {
        return "LAIR_STALE";
    } else if i == 12 {
        return "LAIR_NOTE_MISSING";
    } else if i == 13 {
        return "rules-conflict";
    } else if i == 14 {
        return "rules-revision-required";
    } else if i == 15 {
        return "folder-missing";
    } else if i == 16 {
        return "reply-image-unavailable";
    } else if i == 17 {
        return "file-missing";
    } else if i == 18 {
        return "project-folders-missing";
    } else if i == 19 {
        return "broad-scope-consent";
    } else if i == 20 {
        return "broad-scope-ai";
    }
    return "";
}

// EXPECTED_REFUSALS.size
pub fn refusal_count() -> i64 {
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

// /^(LAIR_[A-Z_]+)(?::|$)/.exec(message)?.[1] as the byte end of the head, 0 when there is none
fn lair_head(m: &str) -> usize {
    let b = m.as_bytes();
    if b.len() < 6 || b[0] != 76 || b[1] != 65 || b[2] != 73 || b[3] != 82 || b[4] != 95 {
        return 0;
    }
    let mut i: usize = 5;
    while i < b.len() && ((b[i] >= 65 && b[i] <= 90) || b[i] == 95) {
        i += 1;
    }
    if i > 5 && (i == b.len() || b[i] == 58) && m.is_char_boundary(i) {
        return i;
    }
    return 0;
}

// refusalCode (l46) over host-read params: has_code = `typeof error?.code === 'string'`, code = that string,
// is_error = `error instanceof Error`, message = `error.message`, pending = `pending(error)`.
// 0 undefined, 1 the code, 2 the message head, 3 'receipt-pending'
fn refusal_of(has_code: bool, code: &str, is_error: bool, message: &str, pending: bool) -> i64 {
    if has_code && is_expected(code) {
        return 1;
    }
    if is_error {
        let head: usize = lair_head(message);
        if head > 0 && is_expected(&message[..head]) {
            return 2;
        }
    }
    if pending {
        return 3;
    }
    return 0;
}

// refusalCode(...) !== undefined
pub fn refusal_code_has(has_code: bool, code: &str, is_error: bool, message: &str, pending: bool) -> bool {
    return refusal_of(has_code, code, is_error, message, pending) != 0;
}

// refusalCode(...) ?? '' (every code it returns is non-empty, so '' is undefined)
pub fn refusal_code_text(has_code: bool, code: &str, is_error: bool, message: &str, pending: bool) -> String {
    let kind: i64 = refusal_of(has_code, code, is_error, message, pending);
    if kind == 1 {
        return code.to_string();
    }
    if kind == 2 {
        return message[..lair_head(message)].to_string();
    }
    if kind == 3 {
        return "receipt-pending".to_string();
    }
    return String::new();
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
// `loggable(...)` and `(has_stack, stack)` the `error.stack?.replace(...)` result, both made on the host
pub fn error_line(kind: &str, has_stack: bool, stack: &str, text: &str, keys: &[String], escaped: &[String], home: &str) -> String {
    let mut out: String = String::with_capacity(kind.len() + 32);
    out.push_str("요청 처리 오류 · ");
    out.push_str(kind);
    out.push_str(" · ");
    if has_stack {
        out.push_str(stack);
    } else {
        let line: String = log_text(text, default_maximum(), keys, escaped, home);
        out = push_line(out, &line);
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
