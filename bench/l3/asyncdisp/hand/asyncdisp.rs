// Hand Rust for LMAP-XI: Lair dc75b4738 src/shared/async-reply.ts 41-96 (parseAsyncReply, answerLines, asyncReplyDisplay)
// with the message asyncQuestion.answerLine (src/shared/i18n/async-question.ts). The tape reader and the string decoder
// are copied from bench/l3/jsonredact/hand/jsonredact.rs (LMAP-VX; jsonredact.rs lines 10-17 limits, 19-141, 416-469).

const NESTING_MAX: usize = 128;
/// Largest input and node count the tape reader accepts (pkgs/json `limit_input_bytes` / `limit_records`).
const INPUT_MAX: usize = 16 * 1024 * 1024;
const RECORDS_MAX: usize = 1048576;
/// Number.MAX_SAFE_INTEGER.
const SAFE_MAX: u64 = 9007199254740991;
const EXPONENT_CAP: i64 = 1000000000;

#[derive(Clone, Copy)]
pub enum Lang { Ko, En }

pub struct Row { pub question: String, pub answer: String, pub item_id: Option<String>, pub index: Option<usize> }

// ---------------------------------------------------------------- jsonredact copy: tape reader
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
fn read_tape(text: &str) -> Option<Vec<Node<'_>>> {
    if text.len() > INPUT_MAX { return None; }
    let mut reader = Reader { text, pos: 0, tape: Vec::new() };
    reader.value(0)?;
    reader.skip_space();
    if reader.pos != text.len() { return None; }
    if reader.tape.len() > RECORDS_MAX { return None; }
    Some(reader.tape)
}

// ---------------------------------------------------------------- jsonkeep: JSON string writer


// ---------------------------------------------------------------- jsonredact copy: string decoder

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

// ---------------------------------------------------------------- async-reply.ts

fn open() -> &'static str { "<send_user_message_question_reply>" }

fn close() -> &'static str { "</send_user_message_question_reply>" }

fn item_kind() -> &'static str { "request_user_input_async" }

/// Bytes of the JS white space character that starts at `b[k]`, 0 when none does.
fn space_len(b: &[u8], k: usize) -> usize {
    let c = b[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c < 0xc2 { return 0; }
    if c == 0xc2 { return if k + 1 < b.len() && b[k + 1] == 0xa0 { 2 } else { 0 }; }
    if k + 2 >= b.len() { return 0; }
    let (d, e) = (b[k + 1], b[k + 2]);
    let space = match c {
        0xe1 => d == 0x9a && e == 0x80,
        0xe2 => (d == 0x80 && ((0x80..=0x8a).contains(&e) || e == 0xa8 || e == 0xa9 || e == 0xaf)) || (d == 0x81 && e == 0x9f),
        0xe3 => d == 0x80 && e == 0x80,
        0xef => d == 0xbb && e == 0xbf,
        _ => false,
    };
    if space { 3 } else { 0 }
}

/// `trimStart()`.
fn trim_start(t: &str) -> &str {
    let b = t.as_bytes();
    let mut k = 0;
    while k < b.len() {
        let n = space_len(b, k);
        if n == 0 { break; }
        k += n;
    }
    &t[k..]
}

/// `trimEnd()`.
fn trim_end(t: &str) -> &str {
    let b = t.as_bytes();
    let mut end = b.len();
    while end > 0 {
        if space_len(&b[..end], end - 1) == 1 { end -= 1; }
        else if end >= 2 && space_len(&b[..end], end - 2) == 2 { end -= 2; }
        else if end >= 3 && space_len(&b[..end], end - 3) == 3 { end -= 3; }
        else { break; }
    }
    &t[..end]
}

/// `tag` stands at byte `at` of `t`.
fn has_at(t: &str, at: usize, tag: &str) -> bool { t.as_bytes()[at..].starts_with(tag.as_bytes()) }

fn starts_open(t: &str) -> bool { has_at(t, 0, open()) }

/// The value of a string token (quotes included in `raw`).
fn text_value(raw: &str) -> String {
    let b = body(raw);
    if has_escape(b) { decode(b) } else { b.to_string() }
}

enum Field { Answer, Question, ItemId, Other }

fn field_of(name: &str) -> Field {
    if name == "answer" { return Field::Answer; }
    if name == "question" { return Field::Question; }
    if name == "questionItemId" { return Field::ItemId; }
    Field::Other
}

fn key_field(raw: &str) -> Field {
    let b = body(raw);
    if has_escape(b) { return field_of(&decode(b)); }
    field_of(b)
}

fn is_item_kind(raw: &str) -> bool {
    let b = body(raw);
    if has_escape(b) { return decode(b) == item_kind(); }
    b == item_kind()
}

fn is_digit_at(b: &[u8], k: usize) -> bool { k < b.len() && b[k].is_ascii_digit() }

fn digits_end(b: &[u8], from: usize) -> usize {
    let mut k = from;
    while is_digit_at(b, k) { k += 1; }
    k
}

/// The exponent digits from `b[from..]`, capped.
fn exponent(b: &[u8], from: usize) -> i64 {
    let mut k = from;
    let mut v: i64 = 0;
    while is_digit_at(b, k) {
        if v < EXPONENT_CAP { v = v * 10 + i64::from(b[k] - b'0'); }
        k += 1;
    }
    v
}

/// `Number.isInteger(n) && n >= 0` read exactly from a JSON number token, up to 2^53 - 1.
fn safe_integer(token: &str) -> Option<usize> {
    let b = token.as_bytes();
    let negative = !b.is_empty() && b[0] == b'-';
    let start = usize::from(negative);
    let int_end = digits_end(b, start);
    let int_len = int_end - start;
    let mut frac = int_end;
    let mut k = int_end;
    if k < b.len() && b[k] == b'.' {
        frac = k + 1;
        k = digits_end(b, frac);
    }
    let frac_len = k - frac;
    let mut exp: i64 = 0;
    if k < b.len() && (b[k] == b'e' || b[k] == b'E') {
        k += 1;
        let down = k < b.len() && b[k] == b'-';
        if k < b.len() && (b[k] == b'-' || b[k] == b'+') { k += 1; }
        exp = exponent(b, k);
        if down { exp = -exp; }
    }
    // `point` digits of the int + fraction run stand before the decimal point.
    let point = int_len as i64 + exp;
    let digits = int_len + frac_len;
    let mut v: u64 = 0;
    let mut i = 0;
    while i < digits {
        let at = if i < int_len { start + i } else { frac + (i - int_len) };
        let d = u64::from(b[at] - b'0');
        if (i as i64) < point {
            v = v * 10 + d;
            if v > SAFE_MAX { return None; }
        } else if d != 0 {
            return None;
        }
        i += 1;
    }
    if v == 0 { return Some(0); }
    if negative { return None; }
    let mut p = digits as i64;
    while p < point {
        v *= 10;
        if v > SAFE_MAX { return None; }
        p += 1;
    }
    Some(v as usize)
}

/// Sets `item_id` / `index` when `id_text` is the JSON `[ITEM_KIND, string, integer >= 0]`.
fn set_item_ref(row: &mut Row, id_text: &str) {
    let Some(tape) = read_tape(id_text) else { return; };
    if tape[0].kind != Kind::Array { return; }
    let stop = tape[0].next;
    if stop <= 1 { return; }
    let second = tape[1].next;
    if second >= stop { return; }
    let third = tape[second].next;
    if third >= stop { return; }
    if tape[third].next != stop { return; }
    if tape[1].kind != Kind::Text || tape[second].kind != Kind::Text || tape[third].kind != Kind::Number { return; }
    if !is_item_kind(tape[1].raw) { return; }
    let Some(index) = safe_integer(tape[third].raw) else { return; };
    row.item_id = Some(text_value(tape[second].raw));
    row.index = Some(index);
}

/// One list element: an object with string `answer` / `question` and an absent or string `questionItemId`.
fn row_of(tape: &[Node], at: usize) -> Option<Row> {
    if tape[at].kind != Kind::Object { return None; }
    let stop = tape[at].next;
    let mut answer = None;
    let mut question = None;
    let mut item = None;
    let mut j = at + 1;
    while j < stop {
        // the last duplicate wins
        match key_field(tape[j].raw) {
            Field::Answer => answer = Some(j + 1),
            Field::Question => question = Some(j + 1),
            Field::ItemId => item = Some(j + 1),
            Field::Other => {}
        }
        j = tape[j + 1].next;
    }
    let (a, q) = (answer?, question?);
    if tape[a].kind != Kind::Text || tape[q].kind != Kind::Text { return None; }
    if let Some(i) = item {
        if tape[i].kind != Kind::Text { return None; }
    }
    let mut row = Row { question: text_value(tape[q].raw), answer: text_value(tape[a].raw), item_id: None, index: None };
    if let Some(i) = item { set_item_ref(&mut row, &text_value(tape[i].raw)); }
    Some(row)
}

/// The rows of a text that is one complete reply block.
pub fn parse_async_reply(text: &str) -> Option<Vec<Row>> {
    if !starts_open(text) && (text.is_empty() || text.as_bytes()[0] > 32) { return None; }
    let lead = trim_start(text);
    if !starts_open(lead) { return None; }
    let block = trim_end(lead);
    if block.len() < open().len() + close().len() || !has_at(block, block.len() - close().len(), close()) { return None; }
    let json = trim_end(trim_start(&block[open().len()..block.len() - close().len()]));
    let tape = read_tape(json)?;
    let mut rows = Vec::new();
    if tape[0].kind == Kind::Array {
        let stop = tape[0].next;
        let mut j = 1;
        while j < stop {
            rows.push(row_of(&tape, j)?);
            j = tape[j].next;
        }
    } else {
        rows.push(row_of(&tape, 0)?);
    }
    if rows.is_empty() { return None; }
    Some(rows)
}

/// Appends one "question / answer" message per row, separated by a blank line.
fn push_answer_lines(out: &mut String, rows: &[Row], lang: Lang) {
    for (i, row) in rows.iter().enumerate() {
        if i > 0 { out.push_str("\n\n"); }
        match lang {
            Lang::Ko => {
                out.push_str("질문: ");
                out.push_str(&row.question);
                out.push_str("\n답: ");
            }
            Lang::En => {
                out.push_str("Question: ");
                out.push_str(&row.question);
                out.push_str("\nAnswer: ");
            }
        }
        out.push_str(&row.answer);
    }
}

/// `text.includes(OPEN)`.
fn holds_open(text: &str) -> bool {
    let mut k = 0;
    while let Some(n) = text[k..].find('<') {
        let at = k + n;
        if has_at(text, at, open()) { return true; }
        k = at + 1;
    }
    false
}

/// The position of the next "\n\n" from `from`, or the text length.
fn find_break(text: &str, from: usize) -> usize {
    let b = text.as_bytes();
    let mut k = from;
    while let Some(n) = text[k..].find('\n') {
        let at = k + n;
        if at + 1 < b.len() && b[at + 1] == b'\n' { return at; }
        k = at + 1;
    }
    b.len()
}

/// The text to show: reply blocks (the whole text, or paragraphs of it) become question / answer lines.
pub fn async_reply_display(text: &str, lang: Lang) -> String {
    if let Some(rows) = parse_async_reply(text) {
        let mut out = String::new();
        push_answer_lines(&mut out, &rows, lang);
        return out;
    }
    if !holds_open(text) { return text.to_string(); }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut start = 0;
    loop {
        let end = find_break(text, start);
        let part = &text[start..end];
        if starts_open(part) {
            if let Some(rows) = parse_async_reply(part) {
                out.push_str(&text[copied..start]);
                push_answer_lines(&mut out, &rows, lang);
                copied = end;
            }
        }
        if end == text.len() { break; }
        start = end + 2;
    }
    out.push_str(&text[copied..]);
    out
}
