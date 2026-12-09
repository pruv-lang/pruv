//! LMAP-WH hand Rust: Lair f049c81ab src/backend/github.ts `ISSUE_SEARCH_CHARS` / `ISSUE_BODY_CHARS` (1229-1230), `positive`
//! (1232), the pure part of `readIssues` (query clip 1242, list walk 1245-1253 after `ghJson`'s `JSON.parse`) and of
//! `readIssue` (1261, 1265-1268), with `text` (420). The host runs gh and passes its stdout text; texts are UTF-8 `str`,
//! the clip counts are UTF-16 units as in JS.
#![allow(dead_code)]

/// Nesting the tape reader accepts (pkgs/json `limit_depth`).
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

/// `Number.MAX_SAFE_INTEGER`.
const SAFE_MAX: i64 = 9007199254740991;

/// `Number.isSafeInteger(value)` of a canonical number node: its value when it is one (pageshrink `safe_int`).
fn safe_int(node: Node) -> Option<i64> {
    if node.kind != Kind::Number { return None; }
    let (neg, digits) = match node.raw.strip_prefix('-') { Some(d) => (true, d), None => (false, node.raw) };
    if digits.is_empty() || digits.len() > 16 || !digits.bytes().all(|c| c.is_ascii_digit()) { return None; }
    let v: i64 = digits.parse().ok()?;
    if v > SAFE_MAX { return None; }
    Some(if neg { -v } else { v })
}

// ---------------------------------------------------------------- ghwatch (LMAP-VB): JS whitespace, UTF-16 counts

fn space_width(text: &str, i: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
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
fn trim_start(text: &str, lo: usize, hi: usize) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}
// UTF-16 units of text[lo..hi] above cap (copied from actionpick).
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
// Byte length of the longest whole-char prefix of at most cap UTF-16 units (copied from actionpick; KD at an astral pair).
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

// ---------------------------------------------------------------- new: constants, trim end, text / cut / positive

/// `ISSUE_SEARCH_CHARS`.
const ISSUE_SEARCH_CHARS: usize = 200;
/// `ISSUE_BODY_CHARS`.
const ISSUE_BODY_CHARS: usize = 10_000;
/// `positive`'s upper bound (2_147_483_647).
const ISSUE_NUMBER_MAX: i64 = 2_147_483_647;

/// Width of the JS whitespace char that ends at `end` (the mirror of `space_width`), 0 when there is none.
fn space_width_back(text: &str, end: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let last: u8 = b[end - 1];
    if (9 <= last && last <= 13) || last == 32 { return 1; }
    if end >= 2 && b[end - 2] == 194 && last == 160 { return 2; }
    if end >= 3 {
        let a: u8 = b[end - 3];
        let middle: u8 = b[end - 2];
        if (a == 225 && middle == 154 && last == 128)
            || (a == 226 && middle == 128 && ((128 <= last && last <= 138) || last == 168 || last == 169 || last == 175))
            || (a == 226 && middle == 129 && last == 159)
            || (a == 227 && middle == 128 && last == 128)
            || (a == 239 && middle == 187 && last == 191) { return 3; }
    }
    0
}
/// The end of `text[lo..hi]` after `trimEnd`.
fn trim_end(text: &str, lo: usize, hi: usize) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_width_back(text, end);
        if width == 0 || width > end - lo { break; }
        end -= width;
    }
    end
}

/// `readIssues`' query (1242): `search.trim().slice(0, 200).trim()`; `None` when there is no `--search` (no text or an
/// empty clip). The first `trim()`'s end is dropped: the last `trim()` removes the same trailing whitespace of the cut
/// (README, Step 0). The cut never splits a surrogate pair (KD-5).
pub fn issue_query(search: &Option<String>) -> Option<String> {
    let text: &str = search.as_deref()?;
    let lo: usize = trim_start(text, 0, text.len());
    let view: &str = &text[lo..];
    let cut: usize = units_prefix(view, ISSUE_SEARCH_CHARS);
    let end: usize = trim_end(view, 0, cut);
    if end == 0 { return None; }
    Some(view[..end].to_string())
}

pub struct Cut { pub body: String, pub truncated: bool }

/// `body.slice(0, ISSUE_BODY_CHARS)` and `body.length > ISSUE_BODY_CHARS` (1267) of one string.
fn cut_value(value: &str) -> Cut {
    let n: usize = value.len();
    if !units_over(value, 0, n, ISSUE_BODY_CHARS) { return Cut { body: value.to_string(), truncated: false }; }
    let p: usize = units_prefix(value, ISSUE_BODY_CHARS);
    Cut { body: value[..p].to_string(), truncated: true }
}

// ---------------------------------------------------------------- new: node reads, readIssues list walk (1245-1253), readIssue (1261-1268)

/// The value node of the last member `name` of the object node `at` (`JSON.parse` keeps the last of repeated keys);
/// `None` when `at` is not an object or has no such member.
fn get(tape: &[Node], at: Option<usize>, name: &str) -> Option<usize> {
    let at = at?;
    if tape[at].kind != Kind::Object { return None; }
    let mut found = None;
    let mut j = at + 1;
    while j < tape[at].next {
        if key_is(tape[j].raw, name) { found = Some(j + 1); }
        j = tape[j + 1].next;
    }
    found
}

/// `text(value)`: the string value, or `''` (420).
fn text_of(tape: &[Node], at: Option<usize>) -> String {
    match at {
        Some(v) if tape[v].kind == Kind::Text => {
            let b = body(tape[v].raw);
            if has_escape(b) { decode(b) } else { b.to_string() }
        }
        _ => String::new(),
    }
}

/// `text(value)` of the issue body cut to 10000 UTF-16 units.
fn cut_of(tape: &[Node], at: Option<usize>) -> Cut {
    match at {
        Some(v) if tape[v].kind == Kind::Text => {
            let b = body(tape[v].raw);
            if has_escape(b) { cut_value(&decode(b)) } else { cut_value(b) }
        }
        _ => Cut { body: String::new(), truncated: false },
    }
}

/// `positive(value)` (1232): an integer token in 1..=2_147_483_647 (README KD-2).
fn positive(tape: &[Node], at: Option<usize>) -> Option<usize> {
    let v: i64 = safe_int(tape[at?])?;
    if v > 0 && v <= ISSUE_NUMBER_MAX { Some(v as usize) } else { None }
}

/// `(list ?? []).map(x => text(x?.key)).filter(Boolean)` (1250-1251): the non-empty texts of the `key` member of every
/// object of the array node `at`; anything but an array is empty (README KD-3).
fn names(tape: &[Node], at: Option<usize>, key: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(l) = at.filter(|&l| tape[l].kind == Kind::Array) else { return out };
    let mut j = l + 1;
    while j < tape[l].next {
        let name = text_of(tape, get(tape, Some(j), key));
        if !name.is_empty() { out.push(name); }
        j = tape[j].next;
    }
    out
}

pub struct IssueSummary {
    pub number: usize, pub title: String, pub labels: Vec<String>, pub assignees: Vec<String>, pub author: String,
    pub updated_at: String, pub url: String,
}
/// How far the list read got: the text is not JSON (`JSON.parse` throws), it is not an array, or the issues.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListRead { Unparsed, NotArray, Issues }
pub struct IssuesRead { pub read: ListRead, pub issues: Vec<IssueSummary> }

/// One list item (an object with a positive `number`), `None` for every other item (1249).
fn summary_of(tape: &[Node], at: usize) -> Option<IssueSummary> {
    let item = Some(at);
    let number = positive(tape, get(tape, item, "number"))?;
    Some(IssueSummary {
        number,
        title: text_of(tape, get(tape, item, "title")),
        labels: names(tape, get(tape, item, "labels"), "name"),
        assignees: names(tape, get(tape, item, "assignees"), "login"),
        author: text_of(tape, get(tape, get(tape, item, "author"), "login")),
        updated_at: text_of(tape, get(tape, item, "updatedAt")),
        url: text_of(tape, get(tape, item, "url")),
    })
}

/// `readIssues` after `ghJson` (1245-1253): `JSON.parse(stdout)`, `Array.isArray`, and the walk over the items.
pub fn read_issues(stdout: &str) -> IssuesRead {
    let Some(tape) = read_tape(stdout) else { return IssuesRead { read: ListRead::Unparsed, issues: Vec::new() } };
    if tape[0].kind != Kind::Array { return IssuesRead { read: ListRead::NotArray, issues: Vec::new() }; }
    let mut issues: Vec<IssueSummary> = Vec::new();
    let mut j = 1;
    while j < tape[0].next {
        if let Some(issue) = summary_of(&tape, j) { issues.push(issue); }
        j = tape[j].next;
    }
    IssuesRead { read: ListRead::Issues, issues }
}

pub struct IssueDetail {
    pub number: usize, pub title: String, pub body: String, pub truncated: bool, pub author: String, pub url: String,
    pub state: String,
}
/// The `readIssue` verdicts: the issue, the output is not that issue (1265), the number is not positive (1261), or
/// the text is not JSON (`ghJson`'s `JSON.parse` throws).
pub enum IssueRead { Found(IssueDetail), NotIssue, BadNumber, Unparsed }

/// `readIssue` after `githubStatus` (1261, 1265-1268): `positive(number)`, `JSON.parse(stdout)`, `raw.number !== number`
/// and the detail record with the body cut to 10000 units.
pub fn read_issue(stdout: &str, number: i64) -> IssueRead {
    if number < 1 || number > ISSUE_NUMBER_MAX { return IssueRead::BadNumber; }
    let Some(tape) = read_tape(stdout) else { return IssueRead::Unparsed };
    let root = Some(0);
    if positive(&tape, get(&tape, root, "number")) != Some(number as usize) { return IssueRead::NotIssue; }
    let cut = cut_of(&tape, get(&tape, root, "body"));
    IssueRead::Found(IssueDetail {
        number: number as usize,
        title: text_of(&tape, get(&tape, root, "title")),
        body: cut.body, truncated: cut.truncated,
        author: text_of(&tape, get(&tape, get(&tape, root, "author"), "login")),
        url: text_of(&tape, get(&tape, root, "url")),
        state: text_of(&tape, get(&tape, root, "state")),
    })
}
