// LMAP-BL / LMAP-ZV hand Rust: Lair dc75b4738 src/backend/mcp-import-sources.ts, the pure text checks of the MCP
// import scan, written first. Text is UTF-8 walked as bytes (the TS walks UTF-16 units but only tests ASCII bytes:
// README "Bytes and units"). `\s` and `toLowerCase()` are ASCII (KD-1 / KD-2). The callee `redactProviderKeys` and its
// private fns are copied unchanged from bench/l3/keyredact as of LMAP-ZP (local main b8380fd0); keys / escaped are its
// module sets. The fns and types are in the same order as root.pruv (run.py checks names, params and results).
#![allow(dead_code)]

const MAX_TEXT: usize = 1073741824;

// ---------------------------------------------------------------- copied from bench/l3/keyredact (LMAP-ZP), unchanged
// one [start, end) byte run to mask
pub struct Run {
    pub start: usize,
    pub end: usize,
}

// REDACTED (l27)
pub fn redacted() -> &'static str {
    "<redacted>"
}

// out += t[a..b] (a and b are always char boundaries: the cuts are at ASCII bytes or run ends)
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) && out.len() + (b - a) <= MAX_TEXT {
        out.push_str(&t[a..b]);
    }
    out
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


// ---------------------------------------------------------------- JSONC (l118 text step, l144)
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

// source.indexOf('*/', from)
fn block_end(t: &[u8], from: usize) -> Option<usize> {
    let mut i: usize = from;
    while i + 1 < t.len() {
        if t[i] == b'*' && t[i + 1] == b'/' {
            return Some(i);
        }
        i = i + 1;
    }
    return None;
}

// parseJsonc (l119) up to JSON.parse: the text JSON.parse gets before removeTrailingCommas, None where Lair throws
// (an unclosed block comment). Kept text is copied as spans (a span ends only at an ASCII byte)
pub fn jsonc_text(text: &str) -> Option<String> {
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
            match block_end(t, index + 2) {
                None => return None,
                Some(end) => {
                    out = push_span(out, text, from, index);
                    if out.len() + 1 <= MAX_TEXT {
                        out.push_str(" ");
                    }
                    index = end + 2;
                    from = index;
                }
            }
        } else {
            index = index + 1;
        }
    }
    out = push_span(out, text, from, t.len());
    return Some(out);
}

// removeTrailingCommas (l145): a dropped comma ends a span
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

// ---------------------------------------------------------------- samePathText (l231)
// ASCII A..Z -> a..z (KD-2)
fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    return c;
}

// NodeJS.Platform as samePathText reads it
#[derive(Clone, Copy, PartialEq)]
pub enum Platform {
    Darwin,
    Win32,
    Other,
}

pub fn same_path_text(a: &str, b: &str, platform: Platform) -> bool {
    let x = a.as_bytes();
    let y = b.as_bytes();
    if x.len() != y.len() {
        return false;
    }
    let fold = platform == Platform::Darwin || platform == Platform::Win32;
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

// ---------------------------------------------------------------- findVariables (l295)
// McpVariableKind (l292)
#[derive(Clone, Copy, PartialEq)]
pub enum VarKind {
    Input,
    FileRef,
    Variable,
}

// the McpImportReconnect members commandKinds can return
#[derive(Clone, Copy, PartialEq)]
pub enum ReconnectKind {
    Input,
    FileRef,
    CommandVariable,
}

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

// the kind of a `${...}` body starting at a
fn body_kind(t: &[u8], a: usize) -> VarKind {
    if starts_at(t, a, b"input:") {
        return VarKind::Input;
    }
    if starts_at(t, a, b"file:") {
        return VarKind::FileRef;
    }
    return VarKind::Variable;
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

// findVariables (l295): the kinds in match order. `close` is the first `}` at or after
// the last search start (each match start p has no `}` in its literal head, so it is the first `}` after p too)
pub fn find_variables(text: &str) -> Vec<VarKind> {
    let t = text.as_bytes();
    let mut found: Vec<VarKind> = Vec::new();
    let mut close: usize = close_from(t, 0);
    let mut p: usize = 0;
    while p + 1 < t.len() {
        let mut kind: Option<VarKind> = None;
        if t[p] == b'$' && t[p + 1] == b'{' {
            if close < p {
                close = close_from(t, p);
            }
            if close < t.len() {
                kind = Some(body_kind(t, p + 2));
            }
        } else if t[p] == b'{' && (starts_at(t, p + 1, b"env:") || starts_at(t, p + 1, b"file:")) {
            if close < p {
                close = close_from(t, p);
            }
            if close < t.len() {
                if t[p + 1] == b'f' {
                    kind = Some(VarKind::FileRef);
                } else {
                    kind = Some(VarKind::Variable);
                }
            }
        }
        match kind {
            Some(k) => {
                found.push(k);
                p = close + 1;
            }
            None => {
                p = p + 1;
            }
        }
    }
    if dollar_name(t) || percent_name(t) {
        found.push(VarKind::Variable);
    }
    return found;
}

// ---------------------------------------------------------------- SECRET_FLAG (l326), commandKinds (l360)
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

// commandKinds (l360): findVariables(value).map(...), variable becomes command-variable
pub fn command_kinds(value: &str) -> Vec<ReconnectKind> {
    let kinds = find_variables(value);
    let mut out: Vec<ReconnectKind> = Vec::with_capacity(kinds.len());
    let mut k: usize = 0;
    while k < kinds.len() {
        match kinds[k] {
            VarKind::Input => {
                out.push(ReconnectKind::Input);
            }
            VarKind::FileRef => {
                out.push(ReconnectKind::FileRef);
            }
            VarKind::Variable => {
                out.push(ReconnectKind::CommandVariable);
            }
        }
        k = k + 1;
    }
    return out;
}

// ---------------------------------------------------------------- secretLooking (l456)
// one step of the loop; has_next = index + 1 < args.length. An arg over MAX_TEXT is never redacted (LG-14: the
// bound cannot be required on a Vec<String> element)
fn arg_secret(arg: &str, has_next: bool, keys: &[String], escaped: &[String]) -> bool {
    if arg.len() <= MAX_TEXT {
        let red = redact_provider_keys(arg, keys, escaped);
        if red != arg {
            return true;
        }
    }
    let t = arg.as_bytes();
    let mut eq: Option<usize> = None;
    let mut k: usize = 0;
    while k < t.len() {
        if t[k] == b'=' {
            eq = Some(k);
            break;
        }
        k = k + 1;
    }
    let mut flagged: bool = false;
    match eq {
        Some(e) => {
            if e > 0 {
                flagged = secret_flag(&arg[..e]);
            } else {
                flagged = secret_flag(arg);
            }
        }
        None => {
            flagged = secret_flag(arg);
        }
    }
    if flagged {
        match eq {
            Some(e) => {
                if e > 0 && t.len() > e + 1 {
                    return true;
                }
            }
            None => {
                if has_next {
                    return true;
                }
            }
        }
    }
    return false;
}

// secretLooking (l456): keys / escaped = the redactProviderKeys module sets everKeys / everKeysEscaped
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
