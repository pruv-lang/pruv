//! LMAP-VX hand Rust: Lair 9a9c5b848 src/backend/app-actions.ts `redactValue` (783-793) and `maskSecrets` (863-868)
//! with `SECRET_KEY` (238). The host passes `JSON.stringify(value)` text; it is read into the jsonkeep (LMAP-VP) borrowed
//! tape and the redacted / masked copy is written once into one `String` in the input's member order. `redact` is
//! keyredact's (LMAP-AY) `redact_provider_keys` over the params `keys` / `escaped` (`everKeys` / `everKeysEscaped`).
//! Copied unchanged: the jsonkeep tape reader and string writer (026d65a7), the keyredact search (5a1b2e62 port), the
//! actgate `SECRET_KEY` scan. The fns are in the same order as root.pruv.
#![allow(dead_code)]

/// Nesting the tape reader accepts (pkgs/json `limit_depth`).
const NESTING_MAX: usize = 128;
/// Largest input the tape reader accepts (pkgs/json `limit_input_bytes`).
const INPUT_MAX: usize = 16 * 1024 * 1024;
/// keyredact's text cap.
const MAX_TEXT: i64 = 1073741824;

// ---------------------------------------------------------------- jsonkeep (LMAP-VP 026d65a7): tape reader

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Null, Bool, Number, Text, Array, Object, Key }

/// One tape node: its kind, its raw source span and the index of the node after its subtree.
#[derive(Clone, Copy, Debug)]
pub struct Node<'a> { pub kind: Kind, pub raw: &'a str, pub next: usize }

struct Reader<'a> { text: &'a str, pos: usize, tape: Vec<Node<'a>> }

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<u8> { self.text.as_bytes().get(self.pos).copied() }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) { self.pos += 1; }
    }

    fn eat(&mut self, c: u8) -> Option<()> {
        if self.peek() == Some(c) { self.pos += 1; Some(()) } else { None }
    }

    fn word(&mut self, w: &str) -> Option<()> {
        if self.text.as_bytes()[self.pos..].starts_with(w.as_bytes()) { self.pos += w.len(); Some(()) } else { None }
    }

    fn digits(&mut self) -> usize {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) { self.pos += 1; }
        self.pos - start
    }

    fn number(&mut self) -> Option<()> {
        let _ = self.eat(b'-');
        if self.eat(b'0').is_none() && self.digits() == 0 { return None; }
        if self.eat(b'.').is_some() && self.digits() == 0 { return None; }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) { self.pos += 1; }
            if self.digits() == 0 { return None; }
        }
        Some(())
    }

    fn string(&mut self) -> Option<()> {
        self.eat(b'"')?;
        loop {
            match self.peek()? {
                b'"' => { self.pos += 1; return Some(()); }
                b'\\' => {
                    self.pos += 1;
                    match self.peek()? {
                        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => self.pos += 1,
                        b'u' => {
                            let hex = self.text.as_bytes().get(self.pos + 1..self.pos + 5)?;
                            if !hex.iter().all(u8::is_ascii_hexdigit) { return None; }
                            self.pos += 5;
                        }
                        _ => return None,
                    }
                }
                0..=0x1f => return None,
                _ => self.pos += 1,
            }
        }
    }

    fn push(&mut self, kind: Kind, start: usize) {
        let next = self.tape.len() + 1;
        self.tape.push(Node { kind, raw: &self.text[start..self.pos], next });
    }

    fn value(&mut self, depth: usize) -> Option<()> {
        self.skip_space();
        let start = self.pos;
        match self.peek()? {
            b'{' | b'[' => {
                if depth >= NESTING_MAX { return None; }
                let object = self.peek() == Some(b'{');
                let at = self.tape.len();
                self.push(if object { Kind::Object } else { Kind::Array }, start);
                self.pos += 1;
                self.skip_space();
                let close = if object { b'}' } else { b']' };
                if self.eat(close).is_none() {
                    loop {
                        if object {
                            self.skip_space();
                            let key = self.pos;
                            self.string()?;
                            self.push(Kind::Key, key);
                            self.skip_space();
                            self.eat(b':')?;
                        }
                        self.value(depth + 1)?;
                        self.skip_space();
                        if self.eat(b',').is_some() { continue; }
                        self.eat(close)?;
                        break;
                    }
                }
                let next = self.tape.len();
                self.tape[at] = Node { raw: &self.text[start..self.pos], next, ..self.tape[at] };
            }
            b'"' => { self.string()?; self.push(Kind::Text, start); }
            b't' => { self.word("true")?; self.push(Kind::Bool, start); }
            b'f' => { self.word("false")?; self.push(Kind::Bool, start); }
            b'n' => { self.word("null")?; self.push(Kind::Null, start); }
            _ => { self.number()?; self.push(Kind::Number, start); }
        }
        Some(())
    }
}

/// The tape of a JSON text, or `None` when it is not one JSON value (or over the pkgs/json limits).
pub fn read_tape(text: &str) -> Option<Vec<Node<'_>>> {
    if text.len() > INPUT_MAX { return None; }
    let mut reader = Reader { text, pos: 0, tape: Vec::new() };
    reader.value(0)?;
    reader.skip_space();
    if reader.pos != text.len() { return None; }
    Some(reader.tape)
}

// ---------------------------------------------------------------- jsonkeep: JSON string writer

fn hex_digit(v: u8) -> char { char::from(b"0123456789abcdef"[usize::from(v)]) }

/// Appends the body of `JSON.stringify(text)`: runs copied whole, `"` `\` and controls escaped.
fn push_escaped(out: &mut String, text: &str) {
    let mut run = 0;
    for (k, &c) in text.as_bytes().iter().enumerate() {
        if c >= 0x20 && c != b'"' && c != b'\\' { continue; }
        out.push_str(&text[run..k]);
        match c {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x09 => out.push_str("\\t"),
            0x0a => out.push_str("\\n"),
            0x0c => out.push_str("\\f"),
            0x0d => out.push_str("\\r"),
            _ => { out.push_str("\\u00"); out.push(hex_digit(c >> 4)); out.push(hex_digit(c & 15)); }
        }
        run = k + 1;
    }
    out.push_str(&text[run..]);
}

// ---------------------------------------------------------------- keyredact (LMAP-AY): redactProviderKeys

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

// ---------------------------------------------------------------- actgate: SECRET_KEY

// fold(c) == lit at text[at..] for an ASCII lowercase literal.
fn fold_at(b: &[u8], at: usize, lit: &str) -> bool {
    let l: &[u8] = lit.as_bytes();
    if b.len() - at < l.len() { return false; }
    let mut k: usize = 0;
    while k < l.len() {
        let mut c: u8 = b[at + k];
        if 65 <= c && c <= 90 { c += 32; }
        if c != l[k] { return false; }
        k += 1;
    }
    true
}

// SECRET_KEY (:238): /token|secret|password|apikey|(?<!tab|set|pane)key|auth|credential/i. Without the `u` flag the
// case fold maps no non-ASCII letter to ASCII, so an ASCII fold is exact.
fn secret_key(key: &str) -> bool {
    let b: &[u8] = key.as_bytes();
    let mut at: usize = 0;
    while at < b.len() {
        if fold_at(b, at, "token") || fold_at(b, at, "secret") || fold_at(b, at, "password") || fold_at(b, at, "apikey")
            || fold_at(b, at, "auth") || fold_at(b, at, "credential") { return true; }
        if fold_at(b, at, "key") {
            let after_word = (at >= 3 && (fold_at(b, at - 3, "tab") || fold_at(b, at - 3, "set"))) || (at >= 4 && fold_at(b, at - 4, "pane"));
            if !after_word { return true; }
        }
        at += 1;
    }
    false
}


// ---------------------------------------------------------------- new: string tokens, redactValue, maskSecrets

/// Deepest level `redactValue` copies (`depth > 64` gives `'…'`).
const REDACT_DEPTH: usize = 64;
/// Deepest level `maskSecrets` copies (`depth > 6` gives `'…'`).
const MASK_DEPTH: usize = 6;
/// Items `maskSecrets` keeps of an array (`slice(0, 50)`).
const MASK_ITEMS: usize = 50;

/// The body of a string or key token (between its quotes).
fn body(raw: &str) -> &str { &raw[1..raw.len() - 1] }

/// The token body holds an escape, so it must be decoded before a text test.
fn has_escape(body: &str) -> bool { body.as_bytes().contains(&b'\\') }

/// The value of the four hex digits at `b[at..at + 4]`.
fn hex4(b: &[u8], at: usize) -> Option<u32> {
    if at + 4 > b.len() { return None; }
    let mut v: u32 = 0;
    for &c in &b[at..at + 4] { v = v * 16 + char::from(c).to_digit(16)?; }
    Some(v)
}

/// `JSON.parse` of a string token body with an escape: runs copied whole, escapes decoded; a surrogate pair is joined,
/// a lone surrogate (outside the domain, README KD-4) becomes U+FFFD.
fn decode(body: &str) -> String {
    let b = body.as_bytes();
    let mut out = String::with_capacity(body.len());
    let mut run = 0;
    let mut k = 0;
    while k < b.len() {
        if b[k] != b'\\' { k += 1; continue; }
        out.push_str(&body[run..k]);
        if k + 1 >= b.len() { return out; }
        match b[k + 1] {
            b'b' => { out.push('\u{8}'); k += 2; }
            b'f' => { out.push('\u{c}'); k += 2; }
            b'n' => { out.push('\n'); k += 2; }
            b'r' => { out.push('\r'); k += 2; }
            b't' => { out.push('\t'); k += 2; }
            b'u' => {
                let Some(hi) = hex4(b, k + 2) else { return out; };
                k += 6;
                if (0xD800..0xDC00).contains(&hi) && k + 1 < b.len() && b[k] == b'\\' && b[k + 1] == b'u' {
                    if let Some(lo) = hex4(b, k + 2) {
                        if (0xDC00..0xE000).contains(&lo) {
                            out.push(char::from_u32(0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)).unwrap_or('\u{fffd}'));
                            k += 6;
                            run = k;
                            continue;
                        }
                    }
                }
                out.push(char::from_u32(hi).unwrap_or('\u{fffd}'));
            }
            c => { out.push(char::from(c)); k += 2; }
        }
        run = k;
    }
    out.push_str(&body[run..]);
    out
}

/// Appends `JSON.stringify(text)`: the quotes and the escaped body.
fn push_quoted(out: &mut String, text: &str) {
    out.push('"');
    push_escaped(out, text);
    out.push('"');
}

/// Appends `JSON.stringify(redact(text))` for the string token body `body` (decoded first when it holds an escape).
fn push_redacted(out: &mut String, body: &str, keys: &[String], escaped: &[String]) {
    let red = if has_escape(body) {
        redact_provider_keys(&decode(body), keys, escaped)
    } else {
        redact_provider_keys(body, keys, escaped)
    };
    push_quoted(out, &red);
}

/// `redactValue(value, redact, depth, redactKeys)` written to `out` for tape node `at`.
fn redact_node(out: &mut String, tape: &[Node], at: usize, keys: &[String], escaped: &[String], redact_keys: bool, depth: usize) {
    if depth > REDACT_DEPTH { out.push_str("\"\u{2026}\""); return; }
    let node = tape[at];
    match node.kind {
        Kind::Text => push_redacted(out, body(node.raw), keys, escaped),
        Kind::Array => {
            out.push('[');
            let mut j = at + 1;
            while j < node.next {
                if j > at + 1 { out.push(','); }
                redact_node(out, tape, j, keys, escaped, redact_keys, depth + 1);
                j = tape[j].next;
            }
            out.push(']');
        }
        Kind::Object => {
            out.push('{');
            let mut j = at + 1;
            while j < node.next {
                if j > at + 1 { out.push(','); }
                let key = tape[j].raw;
                if redact_keys { push_redacted(out, body(key), keys, escaped); } else { out.push_str(key); }
                out.push(':');
                redact_node(out, tape, j + 1, keys, escaped, redact_keys, depth + 1);
                j = tape[j + 1].next;
            }
            out.push('}');
        }
        _ => out.push_str(node.raw),
    }
}

/// `JSON.stringify(redactValue(JSON.parse(text), redactProviderKeys, 0, redactKeys))` with `everKeys = keys`,
/// `everKeysEscaped = escaped`; `None` when the text is past the tape reader's limits (README KD-3).
pub fn redact_value(text: &str, keys: &[String], escaped: &[String], redact_keys: bool) -> Option<String> {
    let tape = read_tape(text)?;
    let mut out = String::with_capacity(text.len());
    redact_node(&mut out, &tape, 0, keys, escaped, redact_keys, 0);
    Some(out)
}

/// `SECRET_KEY.test(key)` for the key token body `body` (decoded first when it holds an escape).
fn secret_name(body: &str) -> bool {
    if has_escape(body) { secret_key(&decode(body)) } else { secret_key(body) }
}

/// `maskSecrets(value, depth)` written to `out` for tape node `at`.
fn mask_node(out: &mut String, tape: &[Node], at: usize, depth: usize) {
    if depth > MASK_DEPTH { out.push_str("\"\u{2026}\""); return; }
    let node = tape[at];
    match node.kind {
        Kind::Array => {
            out.push('[');
            let mut j = at + 1;
            let mut items = 0;
            while j < node.next && items < MASK_ITEMS {
                if j > at + 1 { out.push(','); }
                mask_node(out, tape, j, depth + 1);
                j = tape[j].next;
                items += 1;
            }
            out.push(']');
        }
        Kind::Object => {
            out.push('{');
            let mut j = at + 1;
            while j < node.next {
                if j > at + 1 { out.push(','); }
                let key = tape[j].raw;
                out.push_str(key);
                out.push(':');
                if secret_name(body(key)) { out.push_str("\"***\""); } else { mask_node(out, tape, j + 1, depth + 1); }
                j = tape[j + 1].next;
            }
            out.push('}');
        }
        _ => out.push_str(node.raw),
    }
}

/// `JSON.stringify(maskSecrets(JSON.parse(text)))`; `None` when the text is past the tape reader's limits (KD-3).
pub fn mask_secrets(text: &str) -> Option<String> {
    let tape = read_tape(text)?;
    let mut out = String::with_capacity(text.len());
    mask_node(&mut out, &tape, 0, 0);
    Some(out)
}
