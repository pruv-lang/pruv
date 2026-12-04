// LMAP-BL hand Rust: Lair a82308fe src/backend/mcp-import-sources.ts, the pure text checks of the MCP import scan,
// written first. Text is UTF-8 walked as bytes (the TS walks UTF-16 units but only tests ASCII bytes: README "Bytes
// and units"). `\s` and `toLowerCase()` are ASCII (KD-1 / KD-2). Codes: platform darwin 1 / win32 2 / other 0;
// variable kinds input 0 / file-ref 1 / variable 2 / command-variable 3. The callee `redactProviderKeys` and its
// private fns are copied unchanged from bench/l3/keyredact/hand/keyredact.rs (LMAP-AY); keys / escaped are its module
// sets. The fns are in the same order as root.pruv (run.py checks the names).
#![allow(dead_code)]

const MAX_TEXT: i64 = 1073741824;

// ---------------------------------------------------------------- copied from bench/l3/keyredact (LMAP-AY), unchanged
// REDACTED (l27)
pub fn redacted() -> &'static str {
    return "<redacted>";
}

// out += t[a..b] (a and b are always char boundaries: the cuts are at ASCII bytes or run ends)
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) && (out.len() + (b - a)) as i64 <= MAX_TEXT {
        out.push_str(&t[a..b]);
    }
    return out;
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

// ---------------------------------------------------------------- JSONC (l118 text step, l144)
// parseJsonc's text step: ok = false where Lair throws (an unclosed block comment), text = the text JSON.parse gets
// before removeTrailingCommas ('' when not ok)
pub struct Stripped {
    pub ok: bool,
    pub text: String,
}

// /\s/ as ASCII white space (KD-1)
fn is_ws(b: u8) -> bool {
    return b == 32 || (b >= 9 && b <= 13);
}

// the string skip of both walks: from the opening `"` at i, the index of the closing `"` (or >= len, up to len + 1)
fn string_end(t: &[u8], i: usize) -> usize {
    let mut end: usize = i + 1;
    while end < t.len() && t[end] != b'"' {
        if t[end] == b'\\' {
            end = end + 2;
        } else {
            end = end + 1;
        }
    }
    return end;
}

// the `//` comment skip: from i, the index of the next LF (not consumed), len when none
fn line_end(t: &[u8], i: usize) -> usize {
    let mut end: usize = i;
    while end < t.len() && t[end] != b'\n' {
        end = end + 1;
    }
    return end;
}

// source.indexOf('*/', from), -1 when absent
fn block_end(t: &[u8], from: usize) -> i64 {
    let mut i: usize = from;
    while i + 1 < t.len() {
        if t[i] == b'*' && t[i + 1] == b'/' {
            return i as i64;
        }
        i = i + 1;
    }
    return -1;
}

// parseJsonc (l118) up to JSON.parse: kept text is copied as spans (a span ends only at an ASCII byte)
fn jsonc_strip(text: &str) -> Stripped {
    let t = text.as_bytes();
    let mut index: usize = 0;
    if t.len() >= 3 && t[0] == 0xef && t[1] == 0xbb && t[2] == 0xbf {
        index = 3;
    }
    let mut out = String::with_capacity(t.len());
    let mut from: usize = index;
    while index < t.len() {
        let c = t[index];
        if c == b'"' {
            index = string_end(t, index) + 1;
        } else if c == b'/' && index + 1 < t.len() && t[index + 1] == b'/' {
            out = push_span(out, text, from, index);
            index = line_end(t, index + 2);
            from = index;
        } else if c == b'/' && index + 1 < t.len() && t[index + 1] == b'*' {
            let end = block_end(t, index + 2);
            if end < 0 {
                return Stripped { ok: false, text: String::new() };
            }
            out = push_span(out, text, from, index);
            if (out.len() + 1) as i64 <= MAX_TEXT {
                out.push_str(" ");
            }
            index = end as usize + 2;
            from = index;
        } else {
            index = index + 1;
        }
    }
    out = push_span(out, text, from, t.len());
    return Stripped { ok: true, text: out };
}

pub fn jsonc_ok(text: &str) -> bool {
    let s = jsonc_strip(text);
    return s.ok;
}

pub fn jsonc_text(text: &str) -> String {
    let s = jsonc_strip(text);
    return s.text;
}

// removeTrailingCommas (l144): a dropped comma ends a span
pub fn remove_trailing_commas(text: &str) -> String {
    let t = text.as_bytes();
    let mut out = String::with_capacity(t.len());
    let mut from: usize = 0;
    let mut index: usize = 0;
    while index < t.len() {
        let c = t[index];
        if c == b'"' {
            index = string_end(t, index) + 1;
        } else if c == b',' {
            let mut next: usize = index + 1;
            while next < t.len() && is_ws(t[next]) {
                next = next + 1;
            }
            if next < t.len() && (t[next] == b'}' || t[next] == b']') {
                out = push_span(out, text, from, index);
                from = index + 1;
            }
            index = index + 1;
        } else {
            index = index + 1;
        }
    }
    out = push_span(out, text, from, t.len());
    return out;
}

// ---------------------------------------------------------------- samePathText (l230)
// ASCII A..Z -> a..z (KD-2)
fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    return c;
}

// platform: darwin 1, win32 2, any other 0
pub fn same_path_text(a: &str, b: &str, platform: i64) -> bool {
    let x = a.as_bytes();
    let y = b.as_bytes();
    if x.len() != y.len() {
        return false;
    }
    let fold = platform == 1 || platform == 2;
    let mut k: usize = 0;
    while k < x.len() {
        if fold {
            if lower(x[k]) != lower(y[k]) {
                return false;
            }
        } else if x[k] != y[k] {
            return false;
        }
        k = k + 1;
    }
    return true;
}

// ---------------------------------------------------------------- findVariables (l294)
// [A-Za-z_]
fn is_name_start(c: u8) -> bool {
    return (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95;
}

// [A-Za-z0-9_]
fn is_name_byte(c: u8) -> bool {
    return is_name_start(c) || (c >= 48 && c <= 57);
}

// [0-9A-Fa-f]
fn is_hex(c: u8) -> bool {
    return (c >= 48 && c <= 57) || (c >= 65 && c <= 70) || (c >= 97 && c <= 102);
}

// t[i..] starts with lit (exact bytes)
fn starts_at(t: &[u8], i: usize, lit: &[u8]) -> bool {
    if i + lit.len() > t.len() {
        return false;
    }
    let mut k: usize = 0;
    while k < lit.len() {
        if t[i + k] != lit[k] {
            return false;
        }
        k = k + 1;
    }
    return true;
}

// the first `}` at or after from, len when none
fn close_from(t: &[u8], from: usize) -> usize {
    let mut i: usize = from;
    while i < t.len() && t[i] != b'}' {
        i = i + 1;
    }
    return i;
}

// a `${...}` body starting at a: input 0, file-ref 1, variable 2
fn body_kind(t: &[u8], a: usize) -> i64 {
    if starts_at(t, a, b"input:") {
        return 0;
    }
    if starts_at(t, a, b"file:") {
        return 1;
    }
    return 2;
}

// /(?:^|[\s/:=])\$[A-Za-z_][A-Za-z0-9_]*/.test(text)
fn dollar_name(t: &[u8]) -> bool {
    let mut i: usize = 0;
    while i + 1 < t.len() {
        if t[i] == b'$' && is_name_start(t[i + 1]) {
            if i == 0 || is_ws(t[i - 1]) || t[i - 1] == b'/' || t[i - 1] == b':' || t[i - 1] == b'=' {
                return true;
            }
        }
        i = i + 1;
    }
    return false;
}

// /%(?![0-9A-Fa-f]{2}%)[A-Za-z_][A-Za-z0-9_]*%/.test(text)
fn percent_name(t: &[u8]) -> bool {
    let mut i: usize = 0;
    while i + 2 < t.len() {
        if t[i] == b'%' && is_name_start(t[i + 1]) {
            let encoded = i + 3 < t.len() && is_hex(t[i + 1]) && is_hex(t[i + 2]) && t[i + 3] == b'%';
            if !encoded {
                let mut j: usize = i + 2;
                while j < t.len() && is_name_byte(t[j]) {
                    j = j + 1;
                }
                if j < t.len() && t[j] == b'%' {
                    return true;
                }
            }
        }
        i = i + 1;
    }
    return false;
}

// findVariables (l294): kinds input 0, file-ref 1, variable 2 in match order. `close` is the first `}` at or after
// the last search start (each match start p has no `}` in its literal head, so it is the first `}` after p too)
pub fn find_variables(text: &str) -> Vec<i64> {
    let t = text.as_bytes();
    let mut found: Vec<i64> = Vec::new();
    let mut close: usize = close_from(t, 0);
    let mut p: usize = 0;
    while p + 1 < t.len() {
        let mut kind: i64 = -1;
        if t[p] == b'$' && t[p + 1] == b'{' {
            if close < p {
                close = close_from(t, p);
            }
            if close < t.len() {
                kind = body_kind(t, p + 2);
            }
        } else if t[p] == b'{' && (starts_at(t, p + 1, b"env:") || starts_at(t, p + 1, b"file:")) {
            if close < p {
                close = close_from(t, p);
            }
            if close < t.len() {
                if t[p + 1] == b'f' {
                    kind = 1;
                } else {
                    kind = 2;
                }
            }
        }
        if kind >= 0 {
            found.push(kind);
            p = close + 1;
        } else {
            p = p + 1;
        }
    }
    if dollar_name(t) || percent_name(t) {
        found.push(2);
    }
    return found;
}

// ---------------------------------------------------------------- SECRET_FLAG (l324), commandKinds (l358)
// t[i..] starts with lit, ASCII case-insensitive (lit is lowercase)
fn fold_at(t: &[u8], i: usize, lit: &[u8]) -> bool {
    if i + lit.len() > t.len() {
        return false;
    }
    let mut k: usize = 0;
    while k < lit.len() {
        if lower(t[i + k]) != lit[k] {
            return false;
        }
        k = k + 1;
    }
    return true;
}

// SECRET_FLAG.test(flag): `-` then only [a-z0-9-] (/i, ASCII), holding token / api-key / apikey / password /
// passwd / secret somewhere after the first `-`
pub fn secret_flag(flag: &str) -> bool {
    let t = flag.as_bytes();
    if t.len() < 2 || t[0] != b'-' {
        return false;
    }
    let mut k: usize = 1;
    while k < t.len() {
        let c = lower(t[k]);
        if !((c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 45) {
            return false;
        }
        k = k + 1;
    }
    k = 1;
    while k < t.len() {
        if fold_at(t, k, b"token") || fold_at(t, k, b"apikey") || fold_at(t, k, b"api-key") || fold_at(t, k, b"password")
            || fold_at(t, k, b"passwd") || fold_at(t, k, b"secret") {
            return true;
        }
        k = k + 1;
    }
    return false;
}

// commandKinds (l358): findVariables(value).map(...), variable 2 becomes command-variable 3
pub fn command_kinds(value: &str) -> Vec<i64> {
    let kinds = find_variables(value);
    let mut out: Vec<i64> = Vec::with_capacity(kinds.len());
    let mut k: usize = 0;
    while k < kinds.len() {
        if kinds[k] == 2 {
            out.push(3);
        } else {
            out.push(kinds[k]);
        }
        k = k + 1;
    }
    return out;
}

// ---------------------------------------------------------------- secretLooking (l454)
// one step of the loop; has_next = index + 1 < args.length. An arg over MAX_TEXT is never redacted (LG-14: the
// bound cannot be required on a Vec<String> element)
fn arg_secret(arg: &str, has_next: bool, keys: &[String], escaped: &[String]) -> bool {
    if arg.len() as i64 <= MAX_TEXT {
        let red = redact_provider_keys(arg, keys, escaped);
        if red != arg {
            return true;
        }
    }
    let t = arg.as_bytes();
    let mut eq: i64 = -1;
    let mut k: usize = 0;
    while k < t.len() {
        if t[k] == b'=' {
            eq = k as i64;
            break;
        }
        k = k + 1;
    }
    let flagged: bool;
    if eq > 0 {
        flagged = secret_flag(&arg[..eq as usize]);
    } else {
        flagged = secret_flag(arg);
    }
    if flagged {
        if eq > 0 && t.len() as i64 > eq + 1 {
            return true;
        }
        if eq < 0 && has_next {
            return true;
        }
    }
    return false;
}

// secretLooking (l454): keys / escaped = the redactProviderKeys module sets everKeys / everKeysEscaped
pub fn secret_looking(args: &[String], keys: &[String], escaped: &[String]) -> bool {
    let mut index: usize = 0;
    while index < args.len() {
        if arg_secret(&args[index], index + 1 < args.len(), keys, escaped) {
            return true;
        }
        index = index + 1;
    }
    return false;
}
