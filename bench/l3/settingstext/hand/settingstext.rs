//! LMAP-WA hand Rust: Lair src/remote/phone-events.ts `settingsText1` (148-153) and src/remote/phone-shapes.ts
//! `withoutNullAccounts` (1713-1715) (Lair 9a9c5b848). The host passes `JSON.stringify(body)` text; this module reads
//! it into a borrowed tape (the tape reader is copied unchanged from bench/l3/jsonkeep/hand/jsonkeep.rs) and copies
//! raw tokens, the same walk the Pruv port makes over pkgs/json's tape (jsonkeep README KD-2).

/// Nesting the tape reader accepts (pkgs/json `limit_depth`).
const NESTING_MAX: usize = 128;
/// Largest input the tape reader accepts (pkgs/json `limit_input_bytes`).
const INPUT_MAX: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Null, Bool, Number, Text, Array, Object, Key }

/// One tape node: its kind, its raw source span and the index of the node after its subtree.
#[derive(Clone, Copy, Debug)]
pub struct Node<'a> { pub kind: Kind, pub raw: &'a str, pub next: usize }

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
fn read_tape(text: &str) -> Option<Vec<Node<'_>>> {
    if text.len() > INPUT_MAX { return None; }
    let mut reader = Reader { text, pos: 0, tape: Vec::new() };
    reader.value(0)?;
    reader.skip_space();
    if reader.pos != text.len() { return None; }
    Some(reader.tape)
}

// ---------------------------------------------------------------- tape walk

/// Byte offset of the span `raw` inside `text` (every tape span borrows the text).
fn at(text: &str, raw: &str) -> usize { raw.as_ptr() as usize - text.as_ptr() as usize }

// ---------------------------------------------------------------- writer

/// Output ceiling, the Pruv port's `2^39 - 16` push guard (never reached from a 16 MiB body).
const CAP: usize = (1 << 39) - 16;

fn put(out: &mut String, piece: &str) {
    if out.len() + piece.len() <= CAP { out.push_str(piece); }
}

fn put_index(out: &mut String, n: usize) {
    if out.len() + 20 > CAP { return; }
    let mut buf = [0u8; 20];
    let mut k = buf.len();
    let mut v = n;
    loop {
        k -= 1;
        buf[k] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 { break; }
    }
    out.push_str(std::str::from_utf8(&buf[k..]).unwrap());
}

// ---------------------------------------------------------------- settingsText1 / withoutNullAccounts

/// `record[key]` on object node `at`: the value node of the first member whose key token is `key` (quotes included).
fn member_value(tape: &[Node], id: usize, key: &str) -> Option<usize> {
    let stop = tape[id].next;
    let mut j = id + 1;
    while j < stop {
        if tape[j].raw == key { return Some(j + 1); }
        j = tape[j + 1].next;
    }
    None
}

/// `Object.values(accounts).includes(null)` for an object.
fn object_has_null(tape: &[Node], id: usize) -> bool {
    let stop = tape[id].next;
    let mut j = id + 1;
    while j < stop {
        if tape[j + 1].kind == Kind::Null { return true; }
        j = tape[j + 1].next;
    }
    false
}

/// `Object.values(accounts).includes(null)` for an array.
fn array_has_null(tape: &[Node], id: usize) -> bool {
    let stop = tape[id].next;
    let mut j = id + 1;
    while j < stop {
        if tape[j].kind == Kind::Null { return true; }
        j = tape[j].next;
    }
    false
}

/// `withoutNullAccounts` on an object: `{` + the members whose value is not null, as written + `}`.
fn push_members(out: &mut String, text: &str, tape: &[Node], id: usize) {
    let stop = tape[id].next;
    put(out, "{");
    let mut first = true;
    let mut j = id + 1;
    while j < stop {
        let key = tape[j];
        let value = tape[j + 1];
        j = value.next;
        if value.kind == Kind::Null { continue; }
        if !first { put(out, ","); }
        put(out, &text[at(text, key.raw)..at(text, value.raw) + value.raw.len()]);
        first = false;
    }
    put(out, "}");
}

/// `withoutNullAccounts` on an array (`Object.entries` gives the index keys): `{"i":value,...}` for non-null elements.
fn push_elements(out: &mut String, tape: &[Node], id: usize) {
    let stop = tape[id].next;
    put(out, "{");
    let mut first = true;
    let mut index = 0;
    let mut j = id + 1;
    while j < stop {
        let value = tape[j];
        if value.kind != Kind::Null {
            if !first { put(out, ","); }
            put(out, "\"");
            put_index(out, index);
            put(out, "\":");
            put(out, value.raw);
            first = false;
        }
        index += 1;
        j = value.next;
    }
    put(out, "}");
}

/// `settingsText1` on the read tape: `None` (undefined) unless `body.newChatDefault.accounts` is an object or array
/// holding a null; else the text with that value replaced by `withoutNullAccounts` (the spread keeps every key in place).
fn without_null_accounts(text: &str, tape: &[Node]) -> Option<String> {
    if tape[0].kind != Kind::Object { return None; }
    let d = member_value(tape, 0, "\"newChatDefault\"")?;
    if tape[d].kind != Kind::Object { return None; }
    let a = member_value(tape, d, "\"accounts\"")?;
    let accounts = tape[a];
    match accounts.kind {
        Kind::Object => if !object_has_null(tape, a) { return None; },
        Kind::Array => if !array_has_null(tape, a) { return None; },
        _ => return None,
    }
    let lo = at(text, accounts.raw);
    let hi = lo + accounts.raw.len();
    let mut out = String::with_capacity(text.len() + 16);
    put(&mut out, &text[..lo]);
    if accounts.kind == Kind::Object { push_members(&mut out, text, tape, a); } else { push_elements(&mut out, tape, a); }
    put(&mut out, &text[hi..]);
    Some(out)
}

/// `settingsText1(JSON.parse(body))` as JSON text; `None` is `undefined`.
pub fn settings_text1(body: &str) -> Option<String> {
    let tape = read_tape(body)?;
    without_null_accounts(body, &tape)
}
