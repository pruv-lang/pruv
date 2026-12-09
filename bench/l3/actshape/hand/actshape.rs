//! LMAP-WI hand Rust: Lair f049c81ab src/backend/app-actions.ts `PARAM_LIST_MAX` (242), `clip` (298), `withoutDocRefs` (493-495),
//! `shapeParam` (498-516), `APP_FILLED` (519), `compactParams` (692-704), `outcomeDetailParts` / `outcomeDetail` (957-971) and
//! `drawResultNotes` (974-990). The host passes `JSON.stringify` text; texts are UTF-8 `str`, the clip counts are UTF-16 units
//! as in JS. Callees copied unchanged: the pkgs/json-limited tape reader and `decode` (ghissues / jsonkeep), the JS trim set,
//! `clip` and `without_doc_refs` (cardargs).
#![allow(dead_code)]
use std::collections::HashMap;

const NESTING_MAX: usize = 128;
/// Largest input the tape reader accepts (pkgs/json `limit_input_bytes`).
const INPUT_MAX: usize = 16 * 1024 * 1024;

// ---------------------------------------------------------------- jsonkeep (LMAP-VP 026d65a7) via pageshrink (LMAP-VY): tape reader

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

/// The decoded name of a key node.
fn key_is(raw: &str, name: &str) -> bool {
    let b = body(raw);
    if has_escape(b) { decode(b) == name } else { b == name }
}



// ---- JS String.prototype.trim set and UTF-16 unit counts (copied from bench/l3/actionpick, LMAP-UW, itself from
// bench/l3/schedpick LMAP-TG). `wide` is false everywhere in this piece.
fn space_width(text: &str, i: usize, wide: bool) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if wide {
        if a < 32 || a == 127 { return 1; }
        if a == 194 && b.len() - i >= 2 && 128 <= b[i + 1] && b[i + 1] <= 159 { return 2; }
    }
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}

fn space_before(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    if space_width(text, hi - 1, wide) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2, wide) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3, wide) == 3 { return 3; }
    0
}

fn trim_start(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start, wide);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}

fn trim_end(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_before(text, lo, end, wide);
        if width == 0 { break; }
        end -= width;
    }
    end
}

// UTF-16 length of text[lo..hi] from UTF-8 bytes (4-byte sequences are two units), stopping once past `cap`.
fn units_over(text: &str, lo: usize, hi: usize, cap: usize) -> bool {
    let b: &[u8] = text.as_bytes();
    let mut units: usize = 0;
    for &c in &b[lo..hi] {
        if c < 128 || c >= 192 {
            units += if c >= 240 { 2 } else { 1 };
            if units > cap { return true; }
        }
    }
    false
}

// ---- UTF-16 prefix cut. KD: when `cap` falls inside an astral pair JS keeps the lone high surrogate, this drops the char.
fn units_prefix(text: &str, cap: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut cut: usize = 0;
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c: u8 = b[i];
        if c < 128 || c >= 192 {
            if text.is_char_boundary(i) { cut = i; }
            let w: usize = if c >= 240 { 2 } else { 1 };
            if units + w > cap { return cut; }
            units += w;
        }
        i += 1;
    }
    n
}

// ---- clip (:297), copied unchanged from bench/l3/actionpick (LMAP-UW).
fn push_clipped(mut out: String, value: &str, max: usize) -> String {
    let n: usize = value.len();
    if units_over(value, 0, n, max) {
        let cut: usize = if max > 0 { max - 1 } else { 0 };
        let p: usize = units_prefix(value, cut);
        out.push_str(&value[..p]);
        out.push('\u{2026}');
        return out;
    }
    out.push_str(value);
    out
}

pub fn clip(value: &str, max: usize) -> String { push_clipped(String::new(), value, max) }

// ---- withoutDocRefs (:493-495)
const DOCS: &[u8] = b"docs/";
const SAME_DOC: &[u8] = "같은 문서".as_bytes();

// Width of `(` or `（` at i, else 0.
fn open_width(b: &[u8], i: usize) -> usize {
    if b[i] == 40 { return 1; }
    if b.len() - i >= 3 && b[i] == 239 && b[i + 1] == 188 && b[i + 2] == 136 { return 3; }
    0
}

// Width of `)` or `）` at i, else 0.
fn close_width(b: &[u8], i: usize) -> usize {
    if b[i] == 41 { return 1; }
    if b.len() - i >= 3 && b[i] == 239 && b[i + 1] == 188 && b[i + 2] == 137 { return 3; }
    0
}

fn starts_at(b: &[u8], i: usize, lit: &[u8]) -> bool { b.len() - i >= lit.len() && &b[i..i + lit.len()] == lit }

// First closing paren at or after `from` (b.len() when there is none).
fn next_close(b: &[u8], from: usize) -> usize {
    let mut i: usize = from;
    while i < b.len() && close_width(b, i) == 0 { i += 1; }
    i
}

// Pass 1: drop each `\s*[（(]\s*(?:같은 문서|docs\/)[^）)]*[）)]`. A match starts at the first space of a run (or at the
// paren); `close` caches the next closing paren, so once none is left the rest is copied as is.
fn strip_refs(text: &str) -> String {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut out: String = String::with_capacity(n);
    let mut copied: usize = 0;
    let mut close: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let open: usize = trim_start(text, i, n, false);
        let w: usize = if open < n { open_width(b, open) } else { 0 };
        if w > 0 {
            let inner: usize = trim_start(text, open + w, n, false);
            let lit: usize = if starts_at(b, inner, DOCS) { DOCS.len() } else if starts_at(b, inner, SAME_DOC) { SAME_DOC.len() } else { 0 };
            if lit > 0 {
                let from: usize = inner + lit;
                if close < from { close = next_close(b, from); }
                if close == n { break; }
                out.push_str(&text[copied..i]);
                i = close + close_width(b, close);
                copied = i;
                continue;
            }
        }
        i = if open > i { open } else { i + 1 };
    }
    out.push_str(&text[copied..]);
    out
}

// Pass 2: `.replace(/\s{2,}/g, ' ').trim()`: trim, then each inner run of two or more spaces becomes one ' '.
fn squeeze_runs(text: &str) -> String {
    let n: usize = text.len();
    let start: usize = trim_start(text, 0, n, false);
    let end: usize = trim_end(text, start, n, false);
    let mut out: String = String::with_capacity(end - start);
    let mut copied: usize = start;
    let mut i: usize = start;
    while i < end {
        let w: usize = space_width(text, i, false);
        if w == 0 { i += 1; continue; }
        let run: usize = trim_start(text, i, end, false);
        if run - i > w {
            out.push_str(&text[copied..i]);
            out.push(' ');
            copied = run;
        }
        i = run;
    }
    out.push_str(&text[copied..end]);
    out
}

pub fn without_doc_refs(text: &str) -> String {
    let mid: String = strip_refs(text);
    squeeze_runs(&mid)
}

// ---------------------------------------------------------------- new: constants, JSON writer, node reads

/// `PARAM_LIST_MAX` (242).
const PARAM_LIST_MAX: usize = 40;
/// `clip(description, 120)` (505) and `outcomeDetailParts`' `clip(.., 160)` (961), `outcomeDetail`'s `clip(.., 300)` (969).
const DESCRIPTION_CHARS: usize = 120;
const DETAIL_PART_CHARS: usize = 160;
const DETAIL_CHARS: usize = 300;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang { Ko, En }

/// The host-drawn note / notice texts: `Some` exactly when the result's `noteI18n` / `noticeI18n` member is wire text.
pub struct Drawn { pub note: Option<String>, pub notice: Option<String> }

/// Appends `JSON.stringify(text)`: runs copied whole, `"` `\` and controls escaped.
fn push_quoted(out: &mut String, text: &str) {
    out.push('"');
    let b: &[u8] = text.as_bytes();
    let mut run: usize = 0;
    for k in 0..b.len() {
        let c: u8 = b[k];
        if c < 32 || c == 34 || c == 92 {
            out.push_str(&text[run..k]);
            match c {
                34 => out.push_str("\\\""),
                92 => out.push_str("\\\\"),
                8 => out.push_str("\\b"),
                9 => out.push_str("\\t"),
                10 => out.push_str("\\n"),
                12 => out.push_str("\\f"),
                13 => out.push_str("\\r"),
                _ => out.push_str(&format!("\\u{:04x}", c)),
            }
            run = k + 1;
        }
    }
    out.push_str(&text[run..]);
    out.push('"');
}

/// The value node of the last member `name` of the object node `at` (`JSON.parse` keeps the last of repeated keys);
/// `None` when `at` is not an object or has no such member.
fn get(tape: &[Node], at: usize, name: &str) -> Option<usize> {
    if tape[at].kind != Kind::Object { return None; }
    let mut found = None;
    let mut j = at + 1;
    while j < tape[at].next {
        if key_is(tape[j].raw, name) { found = Some(j + 1); }
        j = tape[j + 1].next;
    }
    found
}

/// The decoded string of a text node.
fn text_value(raw: &str) -> String {
    let b = body(raw);
    if has_escape(b) { decode(b) } else { b.to_string() }
}

/// `Array.isArray(value) && value.some(isRecord)` for the array node `at`.
fn holds_record(tape: &[Node], at: usize) -> bool {
    let mut j = at + 1;
    while j < tape[at].next {
        if tape[j].kind == Kind::Object { return true; }
        j = tape[j].next;
    }
    false
}

/// The first `PARAM_LIST_MAX` elements of the array node `at`, each written by `item`.
fn push_list(out: &mut String, tape: &[Node], at: usize, mut item: impl FnMut(&mut String, usize)) {
    out.push('[');
    let mut count = 0;
    let mut j = at + 1;
    while j < tape[at].next && count < PARAM_LIST_MAX {
        if count > 0 { out.push(','); }
        item(out, j);
        count += 1;
        j = tape[j].next;
    }
    out.push(']');
}

// ---------------------------------------------------------------- shapeParam (498-516)

/// `value.slice(0, PARAM_LIST_MAX)` of a raw array, the items copied unchanged.
fn push_raw_list(out: &mut String, tape: &[Node], at: usize) {
    push_list(out, tape, at, |out, j| out.push_str(tape[j].raw));
}

/// `shapeParam(tape[id], depth, language)` appended to `out`.
fn shape_node(out: &mut String, tape: &[Node], id: usize, depth: usize, english: &HashMap<String, String>, lang: Lang) {
    match tape[id].kind {
        Kind::Array => push_list(out, tape, id, |out, j| {
            if tape[j].kind == Kind::Object { shape_node(out, tape, j, depth, english, lang) } else { out.push_str(tape[j].raw) }
        }),
        Kind::Object => shape_record(out, tape, id, depth, english, lang),
        _ => out.push_str(tape[id].raw),
    }
}

/// What `shapeParam` does with member `key: value` of a record at `depth`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keep { Drop, Description, Properties, Nested, RawList, Raw }

fn keep_of(tape: &[Node], key: &str, v: usize, depth: usize) -> Keep {
    let kind = tape[v].kind;
    if key_is(key, "description") {
        if kind == Kind::Text && !body(tape[v].raw).is_empty() { Keep::Description } else { Keep::Drop }
    } else if key_is(key, "properties") && kind == Kind::Object {
        if depth > 0 { Keep::Properties } else { Keep::Drop }
    } else if kind == Kind::Object || (kind == Kind::Array && holds_record(tape, v)) {
        if depth > 0 { Keep::Nested } else { Keep::Drop }
    } else if kind == Kind::Array && !key_is(key, "enum") {
        Keep::RawList
    } else {
        Keep::Raw
    }
}

fn shape_record(out: &mut String, tape: &[Node], id: usize, depth: usize, english: &HashMap<String, String>, lang: Lang) {
    out.push('{');
    let mut first = true;
    let mut j = id + 1;
    while j < tape[id].next {
        let v = j + 1;
        let next = tape[v].next;
        let key = tape[j].raw;
        let keep = keep_of(tape, key, v, depth);
        if keep != Keep::Drop {
            if !first { out.push(','); }
            first = false;
            out.push_str(key);
            out.push(':');
            match keep {
                Keep::Description => {
                    let text = text_value(tape[v].raw);
                    let shown: &str = if lang == Lang::Ko { &text } else { english.get(&text).map_or(&text, |e| e) };
                    push_quoted(out, &clip(&without_doc_refs(shown), DESCRIPTION_CHARS));
                }
                Keep::Properties => {
                    out.push('{');
                    let mut m = v + 1;
                    while m < tape[v].next {
                        if m > v + 1 { out.push(','); }
                        out.push_str(tape[m].raw);
                        out.push(':');
                        shape_node(out, tape, m + 1, depth - 1, english, lang);
                        m = tape[m + 1].next;
                    }
                    out.push('}');
                }
                Keep::Nested => shape_node(out, tape, v, depth - 1, english, lang),
                Keep::RawList => push_raw_list(out, tape, v),
                _ => out.push_str(tape[v].raw),
            }
        }
        j = next;
    }
    out.push('}');
}

// ---------------------------------------------------------------- compactParams (692-704)

/// `APP_FILLED[name]?.has(key)` (519).
fn hidden_key(name: &str, key: &str) -> bool {
    (name == "request.send" || name == "request.prepare-send" || name == "request.schedule-save") && key == "requestId"
}

/// `compactParams(entry, language, depth, variants)` as JSON text: the host passes `JSON.stringify(entry.params)`, its
/// translation table, `depth` (PARAM_DEPTH or PARAM_DEPTH_FULL) and, for the create-session action, the text of
/// `createSessionParams(language)`.
pub fn compact_params(name: &str, params: &str, english: &HashMap<String, String>, lang: Lang, depth: usize,
                      variants: bool, create_session: &Option<String>) -> String {
    let empty = || String::from("{\"properties\":{}}");
    let Some(tape) = read_tape(params) else { return empty(); };
    let Some(props) = get(&tape, 0, "properties") else { return empty(); };
    if tape[props].kind != Kind::Object { return empty(); }
    let extra_tape = match create_session { Some(text) => read_tape(text), None => None };
    let extra: &[Node] = extra_tape.as_deref().unwrap_or(&[]);
    let extra_object: bool = !extra.is_empty() && extra[0].kind == Kind::Object;
    let mut out = String::with_capacity(params.len() + 32);
    out.push_str("{\"properties\":{");
    let mut first = true;
    let mut j = props + 1;
    while j < tape[props].next {
        let v = j + 1;
        let next = tape[v].next;
        let key = tape[j].raw;
        if !(hidden_key(name, &text_value(key)) ) {
            if !first { out.push(','); }
            first = false;
            out.push_str(key);
            out.push(':');
            // Object.assign(properties, createSessionParams): an existing member is replaced where it stands.
            match if extra_object { get(extra, 0, &text_value(key)) } else { None } {
                Some(e) => out.push_str(extra[e].raw),
                None => shape_node(&mut out, &tape, v, depth, english, lang),
            }
        }
        j = next;
    }
    if extra_object {
        let mut m = 1;
        while m < extra[0].next {
            let key = text_value(extra[m].raw);
            let mut kept = false;
            let mut k = props + 1;
            while k < tape[props].next {
                let existing = text_value(tape[k].raw);
                if existing == key && !hidden_key(name, &existing) { kept = true; }
                k = tape[k + 1].next;
            }
            if !kept {
                if !first { out.push(','); }
                first = false;
                out.push_str(extra[m].raw);
                out.push(':');
                out.push_str(extra[m + 1].raw);
            }
            m = extra[m + 1].next;
        }
    }
    out.push('}');
    if let Some(r) = get(&tape, 0, "required") {
        if tape[r].kind == Kind::Array {
            let mut kept = String::new();
            let mut j = r + 1;
            while j < tape[r].next {
                let hide = tape[j].kind == Kind::Text && hidden_key(name, &text_value(tape[j].raw));
                if !hide {
                    if !kept.is_empty() { kept.push(','); }
                    kept.push_str(tape[j].raw);
                }
                j = tape[j].next;
            }
            if !kept.is_empty() { out.push_str(",\"required\":["); out.push_str(&kept); out.push(']'); }
        }
    }
    if variants {
        if let Some(w) = get(&tape, 0, "variants") {
            if tape[w].kind == Kind::Array && tape[w].next > w + 1 { out.push_str(",\"variants\":"); out.push_str(tape[w].raw); }
        }
    }
    out.push('}');
    out
}

// ---------------------------------------------------------------- outcomeDetail (957-971)

/// `text.trim().replace(/\s+/g, ' ')` of text[lo..hi]: every whitespace run becomes one space.
fn squeeze_all(text: &str, lo: usize, hi: usize) -> String {
    let mut out: String = String::with_capacity(hi - lo);
    let mut copied: usize = lo;
    let mut i: usize = lo;
    while i < hi {
        let w: usize = space_width(text, i, false);
        if w == 0 { i += 1; continue; }
        let run: usize = trim_start(text, i, hi, false);
        out.push_str(&text[copied..i]);
        out.push(' ');
        copied = run;
        i = run;
    }
    out.push_str(&text[copied..hi]);
    out
}

/// `outcomeDetail(result, language)`: the host passes `JSON.stringify(result)`; `None` also for a result that is not an
/// object (the host passes text only for values `JSON.stringify` can write).
pub fn outcome_detail(result: &str, lang: Lang) -> Option<String> {
    let tape = read_tape(result)?;
    if tape[0].kind != Kind::Object { return None; }
    let mut text = String::new();
    for name in ["message", "error", "reason"] {
        if let Some(v) = get(&tape, 0, name) {
            if tape[v].kind == Kind::Text { text = text_value(tape[v].raw); break; }
        }
    }
    let mut detail = String::new();
    let lo: usize = trim_start(&text, 0, text.len(), false);
    let hi: usize = trim_end(&text, lo, text.len(), false);
    if hi > lo {
        detail = clip(&squeeze_all(&text, lo, hi), DETAIL_PART_CHARS);
    }
    if let Some(c) = get(&tape, 0, "conflicts") {
        if tape[c].kind == Kind::Array && tape[c].next > c + 1 {
            let mut count: usize = 0;
            let mut j = c + 1;
            while j < tape[c].next { count += 1; j = tape[j].next; }
            if !detail.is_empty() { detail.push_str(" \u{b7} "); }
            match lang {
                Lang::Ko => detail.push_str(&format!("충돌 파일 {}개", count)),
                Lang::En => detail.push_str(&format!("{} conflicting files", count)),
            }
        }
    }
    let shown = clip(&detail, DETAIL_CHARS);
    if shown.is_empty() { None } else { Some(shown) }
}

// ---------------------------------------------------------------- drawResultNotes (974-990)

/// `drawResultNotes(result, language)`: the host passes `JSON.stringify(result)` and the drawn texts. A drawn `*I18n`
/// member is removed and its field set where it stands (or appended); a result that is not an object comes back unchanged.
pub fn draw_result_notes(result: &str, drawn: &Drawn) -> String {
    let Some(tape) = read_tape(result) else { return result.to_string(); };
    if tape[0].kind != Kind::Object { return result.to_string(); }
    let fields: [(&str, &str, &Option<String>); 2] = [("note", "noteI18n", &drawn.note), ("notice", "noticeI18n", &drawn.notice)];
    let mut out = String::with_capacity(result.len() + 16);
    out.push('{');
    let mut first = true;
    let mut j = 1;
    while j < tape[0].next {
        let key = tape[j].raw;
        let v = j + 1;
        let next = tape[v].next;
        let mut skip = false;
        let mut replaced: Option<&String> = None;
        for (field, key_field, text) in fields {
            if let Some(t) = text {
                if key_is(key, key_field) { skip = true; }
                if key_is(key, field) { replaced = Some(t); }
            }
        }
        if !skip {
            if !first { out.push(','); }
            first = false;
            out.push_str(key);
            out.push(':');
            match replaced { Some(t) => push_quoted(&mut out, t), None => out.push_str(tape[v].raw) }
        }
        j = next;
    }
    for (field, _, text) in fields {
        if let Some(t) = text {
            if get(&tape, 0, field).is_none() {
                if !first { out.push(','); }
                first = false;
                push_quoted(&mut out, field);
                out.push(':');
                push_quoted(&mut out, t);
            }
        }
    }
    out.push('}');
    out
}
