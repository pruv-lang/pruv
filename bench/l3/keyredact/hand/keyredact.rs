// LMAP-AY / LMAP-ZP hand Rust: Lair dc75b4738 src/backend/provider-accounts.ts key redaction and stderrDiagnosticTail,
// written first. Text is UTF-8 and is searched as bytes (KMP over bytes, where the TS runs over UTF-16 units: same
// occurrence set for well-formed text, README "Bytes and units"). The module sets `everKeys` / `everKeysEscaped` are the
// params `keys` / `escaped`. `trim()` is ASCII 9..13 and 32 (KD-1). The fns are in the same order as root.pruv (run.py
// checks the names).
#![allow(dead_code)]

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
pub fn redacted() -> &'static str {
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
    let mark: &str = redacted();
    replace_runs(text, &all, mark)
}

// the `.slice(-max)` of stderrDiagnosticTail: byte start of the first char at or after `skip` units (KD-3: a pair cut in
// two is left out whole)
fn skip_units(text: &str, skip: usize) -> usize {
    let b = text.as_bytes();
    let mut n: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        let u = byte_units(c);
        if u > 0 && n >= skip {
            return k;
        }
        n += u;
        k += 1;
    }
    b.len()
}

// `^[^\n]*\n?`: the byte after the first newline
fn after_newline(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        if c == 10 {
            return Some(k + 1);
        }
        k += 1;
    }
    None
}

// text[from..] as an owned String
fn rest_of(text: &str, from: usize) -> String {
    push_span(String::new(), text, from, text.len())
}

// `redactProviderKeys(rest.trim())`
fn redact_trimmed(rest: &str, keys: &[String], escaped: &[String]) -> String {
    let lo = trim_lo(rest);
    let hi = trim_hi(rest, lo);
    if !rest.is_char_boundary(lo) || !rest.is_char_boundary(hi) {
        return String::new();
    }
    redact_provider_keys(&rest[lo..hi], keys, escaped)
}

// stderrDiagnosticTail (l244): a buffer that reached its cap drops its first line, then trim, redact, and the last
// `max` UTF-16 units (`max` 0 is `slice(-0)`: the whole text)
pub fn stderr_diagnostic_tail(buffer: &str, cap: usize, max: usize, keys: &[String], escaped: &[String]) -> String {
    let mut from: usize = 0;
    if units_of(buffer) >= cap {
        match after_newline(buffer) {
            None => from = buffer.len(),
            Some(next) => from = next,
        }
    }
    if from > buffer.len() || !buffer.is_char_boundary(from) {
        return String::new();
    }
    let clean = redact_trimmed(&buffer[from..], keys, escaped);
    if max == 0 {
        return clean;
    }
    if clean.len() > MAX_TEXT {
        return clean;
    }
    let n = units_of(&clean);
    if n <= max {
        return clean;
    }
    let start = skip_units(&clean, n - max);
    rest_of(&clean, start)
}
