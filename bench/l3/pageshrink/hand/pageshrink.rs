//! LMAP-VY hand Rust: Lair 9a9c5b848 src/backend/app-actions.ts `RESULT_BYTES` (201), `shrinkPage` (800-824),
//! `longValueText` (836-844) and src/backend/requests/ai-result.ts `AI_RESULT_BYTES` (5), `largestFit` (23-34),
//! `isHighSurrogate` / `isLowSurrogate` (36-37), `alignOffset` (39-41), `fitSlice` (68-77). The host passes
//! `JSON.stringify` text of the live values; texts are UTF-8 `str` and every offset is in UTF-16 units, as in JS.
//! `redact` is keyredact's `redact_provider_keys` over `keys` / `escaped`, and `redactValue` is the jsonredact
//! (LMAP-VX) port, both copied unchanged with the jsonkeep tape reader and string writer.
#![allow(dead_code)]

/// Nesting the tape reader accepts (pkgs/json `limit_depth`).
const NESTING_MAX: usize = 128;
/// Largest input the tape reader accepts (pkgs/json `limit_input_bytes`).
const INPUT_MAX: usize = 16 * 1024 * 1024;
/// keyredact's text cap.
const MAX_TEXT: i64 = 1073741824;

// ---------------------------------------------------------------- jsonredact (LMAP-VX) copy of jsonkeep (LMAP-VP 026d65a7): tape reader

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

// ---------------------------------------------------------------- jsonredact (LMAP-VX): string tokens, redactValue

/// Deepest level `redactValue` copies (`depth > 64` gives `'…'`).
const REDACT_DEPTH: usize = 64;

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


// ---------------------------------------------------------------- new: ai-result fit helpers

/// `AI_RESULT_BYTES`: the byte budget of a `fitSlice` result.
const AI_RESULT_BYTES: usize = 3000;

/// `largestFit(max, fits, min)`: the largest of `min..=max` the binary search finds `fits` true for (`max` when
/// `fits(max)`, `min` when nothing fits). The probes are the same as in JS, so a non-monotone `fits` answers the same.
fn largest_fit(max: usize, fits: impl Fn(usize) -> bool, min: usize) -> usize {
    if fits(max) { return max; }
    let mut low = min;
    let mut high = max - 1;
    while low < high {
        let mid = (low + high).div_ceil(2);
        if fits(mid) { low = mid; } else { high = mid - 1; }
    }
    low
}

/// `text.length`: the UTF-16 units of `text`.
fn units(text: &str) -> usize { text.chars().map(char::len_utf16).sum() }

/// The byte position `count` UTF-16 units after the char boundary `at`, and whether the cut falls inside a surrogate
/// pair (the unit before it is a high surrogate, the one after it a low one: the byte position is then that char's start).
fn unit_cut(text: &str, at: usize, count: usize) -> (usize, bool) {
    let mut pos = at;
    let mut left = count;
    for c in text[at..].chars() {
        if left == 0 { break; }
        let w = c.len_utf16();
        if w > left { return (pos, true); }
        left -= w;
        pos += c.len_utf8();
    }
    (pos, false)
}

/// The high surrogate of the char at byte `at` (a 4-byte char).
fn high_surrogate(text: &str, at: usize) -> u32 {
    let cp = text[at..].chars().next().map_or(0, u32::from);
    0xd800 + ((cp - 0x10000) >> 10)
}

/// `alignOffset(text, offset)` with its byte position: an offset inside a surrogate pair moves one unit back.
fn align_offset(text: &str, offset: usize) -> (usize, usize) {
    let (at, inside) = unit_cut(text, 0, offset);
    if inside { (offset - 1, at) } else { (offset, at) }
}

/// `fitSlice(text, offset, build)`: the end (in units) and the body of the longest slice from `offset` (byte `at`)
/// whose `build(body, end)` text fits `AI_RESULT_BYTES`. A probe body cut inside a pair carries the lone high surrogate
/// as its third argument (JS writes it `\udxxx`); the result never ends inside a pair.
fn fit_slice<'a>(text: &'a str, offset: usize, at: usize, total: usize, build: impl Fn(&str, Option<u32>, usize) -> String) -> (&'a str, usize) {
    if offset >= total { return ("", total); }
    let size = largest_fit((total - offset).min(AI_RESULT_BYTES), |count| {
        let (cut, inside) = unit_cut(text, at, count);
        let lone = if inside { Some(high_surrogate(text, cut)) } else { None };
        build(&text[at..cut], lone, offset + count).len() <= AI_RESULT_BYTES
    }, 1);
    let mut end = offset + size;
    let (mut cut, inside) = unit_cut(text, at, size);
    if inside {
        if end - 1 > offset { end -= 1; } else { end += 1; cut += 4; }
    }
    (&text[at..cut], end)
}

// ---------------------------------------------------------------- new: shrinkPage, longValueText

/// `RESULT_BYTES`: the byte budget of an app-action answer.
const RESULT_BYTES: usize = 4 * 1024;
/// `Number.MAX_SAFE_INTEGER`.
const SAFE_MAX: i64 = 9007199254740991;

/// The decoded name of a key node.
fn key_is(raw: &str, name: &str) -> bool {
    let b = body(raw);
    if has_escape(b) { decode(b) == name } else { b == name }
}

/// The value node of member `name` of the object node `at`.
fn member(tape: &[Node], at: usize, name: &str) -> Option<usize> {
    let mut j = at + 1;
    while j < tape[at].next {
        if key_is(tape[j].raw, name) { return Some(j + 1); }
        j = tape[j + 1].next;
    }
    None
}

/// `Number.isSafeInteger(value)` of a canonical number node: its value when it is one.
fn safe_int(node: Node) -> Option<i64> {
    if node.kind != Kind::Number { return None; }
    let (neg, digits) = match node.raw.strip_prefix('-') { Some(d) => (true, d), None => (false, node.raw) };
    if digits.is_empty() || digits.len() > 16 || !digits.bytes().all(|c| c.is_ascii_digit()) { return None; }
    let v: i64 = digits.parse().ok()?;
    if v > SAFE_MAX { return None; }
    Some(if neg { -v } else { v })
}

/// The element count of the array node `at`.
fn items(tape: &[Node], at: usize) -> usize {
    let mut n = 0;
    let mut j = at + 1;
    while j < tape[at].next { n += 1; j = tape[j].next; }
    n
}

/// `JSON.stringify(page)` with `page = { ...holder, [carrier]: slice(0, count), nextOffset: next, more: true }` for
/// the object node `holder` (the carrier is the member whose key node is `carrier`; `more` only when it is a boolean).
fn push_page(out: &mut String, tape: &[Node], holder: usize, carrier: usize, count: usize, next: i64) {
    out.push('{');
    let mut seen_next = false;
    let mut j = holder + 1;
    while j < tape[holder].next {
        if j > holder + 1 { out.push(','); }
        let key = tape[j].raw;
        out.push_str(key);
        out.push(':');
        let value = tape[j + 1];
        if key_is(key, "nextOffset") {
            seen_next = true;
            out.push_str(&next.to_string());
        } else if j == carrier {
            out.push('[');
            let mut k = j + 2;
            for i in 0..count {
                if i > 0 { out.push(','); }
                out.push_str(tape[k].raw);
                k = tape[k].next;
            }
            out.push(']');
        } else if value.kind == Kind::Bool && key_is(key, "more") {
            out.push_str("true");
        } else {
            out.push_str(value.raw);
        }
        j = value.next;
    }
    if !seen_next {
        out.push_str(",\"nextOffset\":");
        out.push_str(&next.to_string());
    }
    out.push('}');
}

/// `JSON.stringify({ ok: true, outcome, result: whole })` before redaction (`outcome` empty: undefined), `whole` the
/// page or, on the screen channel, the reply with its `data` member replaced by the page.
fn page_text(reply: &str, tape: &[Node], screen: bool, outcome: &str, holder: usize, carrier: usize, count: usize, next: i64) -> String {
    let mut out = String::with_capacity(reply.len() + outcome.len() + 48);
    out.push_str("{\"ok\":true");
    if !outcome.is_empty() {
        out.push_str(",\"outcome\":");
        out.push_str(outcome);
    }
    out.push_str(",\"result\":");
    if screen {
        out.push('{');
        let mut j = 1;
        while j < tape[0].next {
            if j > 1 { out.push(','); }
            out.push_str(tape[j].raw);
            out.push(':');
            if j + 1 == holder { push_page(&mut out, tape, holder, carrier, count, next); } else { out.push_str(tape[j + 1].raw); }
            j = tape[j + 1].next;
        }
        out.push('}');
    } else {
        push_page(&mut out, tape, holder, carrier, count, next);
    }
    out.push('}');
    out
}

/// `shrinkPage(replyResult, screen, args, outcome, redactProviderKeys)` as the `JSON.stringify` text of its
/// `shown` (or `None` for undefined). `reply` is `JSON.stringify(replyResult)` (empty: undefined), `args_offset` is
/// `args.offset` when it is a safe integer, `outcome` is `JSON.stringify(outcome)` (empty: undefined).
pub fn shrink_page(reply: &str, screen: bool, args_offset: Option<i64>, outcome: &str, keys: &[String], escaped: &[String]) -> Option<String> {
    let tape = read_tape(reply)?;
    let holder = if screen {
        if tape[0].kind != Kind::Object { return None; }
        member(&tape, 0, "data")?
    } else { 0 };
    if tape[holder].kind != Kind::Object { return None; }
    let start = member(&tape, holder, "offset").and_then(|v| safe_int(tape[v])).or(args_offset).unwrap_or(0);
    let end = member(&tape, holder, "nextOffset").and_then(|v| safe_int(tape[v]))
        .or_else(|| member(&tape, holder, "total").and_then(|v| safe_int(tape[v])))?;
    if end - start < 2 { return None; }
    let mut carrier = None;
    let mut found = 0;
    let mut j = holder + 1;
    while j < tape[holder].next {
        if tape[j + 1].kind == Kind::Array && items(&tape, j + 1) as i64 == end - start {
            carrier = Some(j);
            found += 1;
        }
        j = tape[j + 1].next;
    }
    let carrier = carrier.filter(|_| found == 1)?;
    let length = items(&tape, carrier + 1);
    let build = |count: usize| redact_value(&page_text(reply, &tape, screen, outcome, holder, carrier, count, start + count as i64), keys, escaped, true);
    let count = largest_fit(length - 1, |count| build(count).is_some_and(|shown| shown.len() <= RESULT_BYTES), 1);
    build(count).filter(|shown| shown.len() <= RESULT_BYTES)
}

/// Appends `JSON.stringify(body)` where a probe body may end in the lone high surrogate `lone`.
fn push_body(out: &mut String, body: &str, lone: Option<u32>) {
    out.push('"');
    push_escaped(out, body);
    if let Some(hi) = lone {
        out.push_str("\\u");
        for shift in [12, 8, 4, 0] { out.push(hex_digit(((hi >> shift) & 15) as u8)); }
    }
    out.push('"');
}

/// `JSON.stringify({ ...head, offset, end, textTotal, nextOffset (end < total), text: body })` for the members of
/// the object node `result` but the one whose key node is `field`: the named members are replaced where they stand
/// (an old `nextOffset` stays when `end == total`), the missing ones are added in that order.
fn push_text_page(out: &mut String, tape: &[Node], result: usize, field: usize, from: usize, end: usize, total: usize, body: &str, lone: Option<u32>) {
    out.push('{');
    let mut first = true;
    let mut seen = [false; 5];
    let mut j = result + 1;
    while j < tape[result].next {
        let value = tape[j + 1];
        if j != field {
            if !first { out.push(','); }
            first = false;
            let key = tape[j].raw;
            out.push_str(key);
            out.push(':');
            if key_is(key, "offset") { seen[0] = true; out.push_str(&from.to_string()); }
            else if key_is(key, "end") { seen[1] = true; out.push_str(&end.to_string()); }
            else if key_is(key, "textTotal") { seen[2] = true; out.push_str(&total.to_string()); }
            else if key_is(key, "nextOffset") { seen[3] = true; if end < total { out.push_str(&end.to_string()); } else { out.push_str(value.raw); } }
            else if key_is(key, "text") { seen[4] = true; push_body(out, body, lone); }
            else { out.push_str(value.raw); }
        }
        j = value.next;
    }
    let mut add = |out: &mut String, name: &str| {
        if !first { out.push(','); }
        first = false;
        out.push('"');
        out.push_str(name);
        out.push_str("\":");
    };
    if !seen[0] { add(out, "offset"); out.push_str(&from.to_string()); }
    if !seen[1] { add(out, "end"); out.push_str(&end.to_string()); }
    if !seen[2] { add(out, "textTotal"); out.push_str(&total.to_string()); }
    if !seen[3] && end < total { add(out, "nextOffset"); out.push_str(&end.to_string()); }
    if !seen[4] { add(out, "text"); push_body(out, body, lone); }
    out.push('}');
}

/// `longValueText(shown, offset, key)`: `shown` is `JSON.stringify(shown)`, `offset` the `offset` argument when it is
/// a safe integer. `None` when `shown.result` is not an object or has no member `key`.
pub fn long_value_text(shown: &str, offset: Option<i64>, key: &str) -> Option<String> {
    let tape = read_tape(shown)?;
    if tape[0].kind != Kind::Object { return None; }
    let result = member(&tape, 0, "result")?;
    if tape[result].kind != Kind::Object { return None; }
    let field = member(&tape, result, key)? - 1;
    let value = tape[field + 1];
    let decoded: String;
    let text: &str = if value.kind == Kind::Text {
        let b = body(value.raw);
        if has_escape(b) { decoded = decode(b); &decoded } else { b }
    } else { value.raw };
    let total = units(text);
    let asked = match offset { Some(o) if o > 0 => (o as usize).min(total), _ => 0 };
    let (from, at) = align_offset(text, asked);
    let build = |body: &str, lone: Option<u32>, end: usize| -> String {
        let mut out = String::with_capacity(shown.len().min(2 * AI_RESULT_BYTES) + 64);
        out.push('{');
        let mut j = 1;
        while j < tape[0].next {
            if j > 1 { out.push(','); }
            out.push_str(tape[j].raw);
            out.push(':');
            if j + 1 == result { push_text_page(&mut out, &tape, result, field, from, end, total, body, lone); } else { out.push_str(tape[j + 1].raw); }
            j = tape[j + 1].next;
        }
        out.push('}');
        out
    };
    let (body, end) = fit_slice(text, from, at, total, &build);
    Some(build(body, None, end))
}
