//! LMAP-VP hand Rust: Lair src/backend/app-actions.ts `clipBytes`, `limited`, `keepResult`, `KEY_FIELD`, `keyFields`
//! (Lair edf5b7659). The host passes `JSON.stringify(value)` text; this module reads it into a borrowed tape (one
//! `Vec<Node>`, every node a raw `&str` span of the input and the index after its subtree) and walks the tape in the
//! input's member order, the same walk the Pruv port makes over pkgs/json's tape. Raw key / number / string tokens are
//! copied as written: canonical `JSON.stringify` output is already what `JSON.stringify(out)` writes (README KD-2).

/// Longest string value (UTF-16 units) `keyFields` keeps.
const STRING_UNITS_MAX: usize = 300;
/// Deepest record `keyFields` reads (the root is depth 0).
const DEPTH_MAX: usize = 3;
/// Nesting the tape reader accepts (pkgs/json `limit_depth`).
const NESTING_MAX: usize = 128;
/// Largest input the tape reader accepts (pkgs/json `limit_input_bytes`).
const INPUT_MAX: usize = 16 * 1024 * 1024;
/// UTF-8 of U+FFFD, which `clipBytes` strips from the end.
const REPLACEMENT: &[u8] = b"\xEF\xBF\xBD";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Null, Bool, Number, Text, Array, Object, Key }

/// One tape node: its kind, its raw source span and the index of the node after its subtree.
#[derive(Clone, Copy, Debug)]
pub struct Node<'a> { pub kind: Kind, pub raw: &'a str, pub next: usize }

/// What `keepResult` hands back; `undefined` input stays on the host.
#[derive(Debug, PartialEq, Eq)]
pub enum Kept {
    /// `keyFields` found nothing (bytes <= 0): `undefined`.
    Absent,
    /// The result fits: the host keeps the same value.
    Same,
    /// bytes <= 0: the key fields object (JSON text).
    Keys(String),
    /// `{ truncated, keys?, preview }` (JSON text).
    Truncated(String),
}

// ---------------------------------------------------------------- clipBytes

/// Where `clipBytes` cuts `text` (len > bytes): the last character end within `bytes`, moved before every trailing
/// U+FFFD (Node decodes a cut tail to U+FFFD and the regex strips all of them, real ones too: README KD-1).
fn clip_end(text: &str, bytes: usize) -> usize {
    let mut end = bytes;
    while !text.is_char_boundary(end) { end -= 1; }
    while text.as_bytes()[..end].ends_with(REPLACEMENT) { end -= REPLACEMENT.len(); }
    end
}

/// `clipBytes`: `text` if it fits in `bytes`, else its prefix up to `clip_end`.
pub fn clip_bytes(text: &str, bytes: usize) -> &str {
    if text.len() <= bytes { return text; }
    &text[..clip_end(text, bytes)]
}

// ---------------------------------------------------------------- JSON string writer

/// Bytes `JSON.stringify` writes for the body of string `text` (without the quotes).
fn escaped_len(text: &str) -> usize {
    let mut n = 0;
    for &c in text.as_bytes() {
        n += match c {
            b'"' | b'\\' | 0x08 | 0x09 | 0x0a | 0x0c | 0x0d => 2,
            0..=0x1f => 6,
            _ => 1,
        };
    }
    n
}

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

// ---------------------------------------------------------------- limited

/// `Math.floor(b * 0.8)` for `b <= 2^40` (README "Integer budget").
fn four_fifths(b: usize) -> usize { b * 4 / 5 }

/// `limited`: `text` if it fits in `bytes`; else `{"ok":true,<extra>,"truncated":true,"preview":...}` with the
/// largest budget of the 0.8 steps that fits, or no preview once the budget is 0. `extra` is the members text of the
/// host's `extra` object (`"k":v,...`, may be empty).
pub fn limited(text: &str, bytes: usize, extra: &str) -> String {
    if text.len() <= bytes { return text.to_string(); }
    let head = 11 + if extra.is_empty() { 0 } else { extra.len() + 1 } + 16;
    let mut budget = four_fifths(bytes).saturating_sub(40);
    let mut end = 0;
    let mut size = head + 1;
    while budget > 0 {
        end = clip_end(text, budget);
        size = head + 12 + escaped_len(&text[..end]) + 2;
        if size <= bytes { break; }
        budget = four_fifths(budget);
    }
    if budget == 0 { size = head + 1; }
    let mut out = String::with_capacity(size);
    out.push_str("{\"ok\":true,");
    if !extra.is_empty() { out.push_str(extra); out.push(','); }
    out.push_str("\"truncated\":true");
    if budget == 0 { out.push('}'); return out; }
    out.push_str(",\"preview\":\"");
    push_escaped(&mut out, &text[..end]);
    out.push_str("\"}");
    out
}

// ---------------------------------------------------------------- tape reader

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

// ---------------------------------------------------------------- KEY_FIELD / keyFields

/// `KEY_FIELD.test(key)` on the decoded key; `raw` is the key token between its quotes (the names hold no
/// escapable character, so the raw and decoded tests agree: README KD-2).
fn key_field(raw: &str) -> bool {
    matches!(raw, "id" | "kind" | "path" | "from" | "to" | "name" | "version" | "revision" | "outcome" | "status"
        | "accepted" | "conflict" | "failed" | "moved" | "count" | "total" | "workFolder" | "workFolderPending")
        || raw.ends_with("Id") || raw.ends_with("Version") || raw.ends_with("Revision") || raw.ends_with("Count")
        || raw.ends_with("Lines")
}

/// UTF-16 length of a string token's value is at most `STRING_UNITS_MAX` (`raw` is the token with its quotes).
fn short_text(raw: &str) -> bool {
    let body = &raw.as_bytes()[1..raw.len() - 1];
    let mut units = 0;
    let mut k = 0;
    while k < body.len() {
        let c = body[k];
        if c == b'\\' {
            units += 1;
            k += if body.get(k + 1) == Some(&b'u') { 6 } else { 2 };
            continue;
        }
        units += match c { 0xf0..=0xff => 2, 0x80..=0xbf => 0, _ => 1 };
        if units > STRING_UNITS_MAX { return false; }
        k += 1;
    }
    units <= STRING_UNITS_MAX
}

/// `keyFields` on record node `at`: the kept members as JSON text, or `None` (not a record, too deep, nothing kept).
fn record_keys(tape: &[Node], at: usize, bytes: usize, depth: usize) -> Option<String> {
    let node = tape[at];
    if node.kind != Kind::Object || depth > DEPTH_MAX { return None; }
    let mut out = String::new();
    let mut j = at + 1;
    while j < node.next {
        let key = tape[j].raw;
        let item_at = j + 1;
        let item = tape[item_at];
        j = item.next;
        let nested;
        let kept = match item.kind {
            Kind::Object => match record_keys(tape, item_at, bytes, depth + 1) {
                Some(text) => { nested = text; nested.as_str() }
                None => continue,
            },
            Kind::Number | Kind::Bool if key_field(&key[1..key.len() - 1]) => item.raw,
            Kind::Text if key_field(&key[1..key.len() - 1]) && short_text(item.raw) => item.raw,
            _ => continue,
        };
        // JSON.stringify(out) after `out[key] = kept`: the open brace or comma, the member and the close brace.
        if out.len() + 1 + key.len() + 1 + kept.len() + 1 > bytes { break; }
        out.push(if out.is_empty() { '{' } else { ',' });
        out.push_str(key);
        out.push(':');
        out.push_str(kept);
    }
    if out.is_empty() { return None; }
    out.push('}');
    Some(out)
}

/// `keyFields(JSON.parse(text), bytes)` as JSON text; `None` is `undefined`.
pub fn key_fields(text: &str, bytes: usize) -> Option<String> {
    let tape = read_tape(text)?;
    record_keys(&tape, 0, bytes, 0)
}

// ---------------------------------------------------------------- keepResult

/// `keepResult(result, bytes, keyBytes)` for a defined result whose `JSON.stringify` is `text`.
pub fn keep_result(text: &str, bytes: i64, key_bytes: usize) -> Kept {
    if bytes <= 0 {
        return match key_fields(text, key_bytes) { Some(keys) => Kept::Keys(keys), None => Kept::Absent };
    }
    let bytes = bytes as usize;
    if text.len() <= bytes { return Kept::Same; }
    let keys = key_fields(text, key_bytes);
    let clip = clip_bytes(text, bytes);
    let keys_len = match &keys { Some(k) => 7 + k.len() + 1, None => 0 };
    let mut out = String::with_capacity(18 + keys_len + 11 + escaped_len(clip) + 2);
    out.push_str("{\"truncated\":true,");
    if let Some(k) = &keys { out.push_str("\"keys\":"); out.push_str(k); out.push(','); }
    out.push_str("\"preview\":\"");
    push_escaped(&mut out, clip);
    out.push_str("\"}");
    Kept::Truncated(out)
}
