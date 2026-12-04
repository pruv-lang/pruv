// LMAP-AY hand Rust: Lair 5a1b2e62 src/backend/provider-accounts.ts key redaction, written first. Text is UTF-8 and
// is searched as bytes (KMP over bytes, where the TS runs over UTF-16 units: same occurrence set for well-formed text,
// README "Bytes and units"). The module sets `everKeys` / `everKeysEscaped` are the params `keys` / `escaped`.
// `trim()` is ASCII 9..13 and 32 (KD-1). The fns are in the same order as root.pruv (run.py checks the names).
#![allow(dead_code)]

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
pub fn redacted() -> &'static str {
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
    let mark: &str = redacted();
    return replace_runs(text, &all, mark);
}
