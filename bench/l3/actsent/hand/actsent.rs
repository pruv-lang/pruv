//! LMAP-WG hand Rust: Lair 3a86c2288 src/backend/app-actions.ts `ID` (243), `isRecord` (299), `readRoot` (326-337, with
//! `REMOTE_AI_TITLE_MAX` from src/shared/core-types.ts 33), `readSentFrom` (339-352), `deliveryOnly` (365-367),
//! `unattendedScreen` (370-372), `LEAN` (384) + `leanResultOf` (416-420), `limitedWithMergeNextStep` (857-860, over the
//! jsonkeep `clipBytes` / `limited` copy, 756-777), `sawExternal` (871-875) and `outcomeDetailI18n` (952-955, with
//! src/shared/i18n/wire.ts `isWireText` 39-46). The host passes canonical `JSON.stringify` text where the TS takes
//! `unknown` (jsonkeep KD-2); texts are UTF-8 `str`, lengths in UTF-16 units as in JS.
#![allow(dead_code)]

// ---------------------------------------------------------------- jsonkeep (LMAP-VP) via ghreview (LMAP-WF): tape reader

/// Nesting the tape reader accepts (pkgs/json `limit_depth`).
const NESTING_MAX: usize = 128;
/// Largest input the tape reader accepts (pkgs/json `limit_input_bytes`).
const INPUT_MAX: usize = 16 * 1024 * 1024;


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

// ---------------------------------------------------------------- jsonkeep (LMAP-VP) / jsonredact (LMAP-VX): string writer and token bodies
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

/// Appends `JSON.stringify(text)`: the quotes and the escaped body.
fn push_quoted(out: &mut String, text: &str) {
    out.push('"');
    push_escaped(out, text);
    out.push('"');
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


// ---------------------------------------------------------------- jsonkeep (LMAP-VP): clipBytes, limited (copied unchanged)

/// UTF-8 of U+FFFD, which `clipBytes` strips from the end.
const REPLACEMENT: &[u8] = b"\xEF\xBF\xBD";

/// Where `clipBytes` cuts `text` (len > bytes): the last character end within `bytes`, moved before every trailing
/// U+FFFD (Node decodes a cut tail to U+FFFD and the regex strips all of them, real ones too: jsonkeep KD-1).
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

/// `Math.floor(b * 0.8)` for `b <= 2^40` (jsonkeep README "Integer budget").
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

// ---------------------------------------------------------------- ghwatch (LMAP-VB) via ghreview: JS whitespace, UTF-16 length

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

// ---------------------------------------------------------------- tape reads (ghreview `get` copy and new helpers)

/// The value node of the last member `name` of the object node `at` (`JSON.parse` keeps the last of repeated keys).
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

/// The string value of node `at`, when it is a string (decoded when it holds an escape).
fn string_of(tape: &[Node], at: Option<usize>) -> Option<String> {
    let v = at?;
    if tape[v].kind != Kind::Text { return None; }
    let b = body(tape[v].raw);
    Some(if has_escape(b) { decode(b) } else { b.to_string() })
}

/// `value === name` for a string node.
fn text_is(tape: &[Node], at: Option<usize>, name: &str) -> bool {
    match at { Some(v) => tape[v].kind == Kind::Text && key_is(tape[v].raw, name), None => false }
}

/// `value === true`.
fn is_true(tape: &[Node], at: Option<usize>) -> bool {
    match at { Some(v) => tape[v].kind == Kind::Bool && tape[v].raw == "true", None => false }
}

/// `isRecord(value)`: an object (not null, not an array).
fn is_record(tape: &[Node], at: Option<usize>) -> bool {
    match at { Some(v) => tape[v].kind == Kind::Object, None => false }
}

/// UTF-16 length of `text` is at most `cap`.
fn units_within(text: &str, cap: usize) -> bool { !units_over(text, 0, text.len(), cap) }

// ---------------------------------------------------------------- ID (:243), readRoot (:326-337), readSentFrom (:339-352)

/// `REMOTE_AI_TITLE_MAX` (core-types.ts 33).
const REMOTE_AI_TITLE_MAX: usize = 120;
/// Longest `deviceId` / `deviceName` (UTF-16 units).
const DEVICE_TEXT_MAX: usize = 200;
/// Longest `sessionTitle` of an AI sender (UTF-16 units).
const SESSION_TITLE_MAX: usize = 500;
/// Largest `chainCount`.
const CHAIN_COUNT_MAX: usize = 1_000_000;

/// `ID.test(value)` of a string node: `^[A-Za-z0-9][A-Za-z0-9_-]{0,127}$` on its raw body (an escape is never an ID
/// char; a `A` spelling is non-canonical, KD-2).
fn id_ok(tape: &[Node], at: Option<usize>) -> bool {
    let Some(v) = at else { return false; };
    if tape[v].kind != Kind::Text { return false; }
    let b = body(tape[v].raw).as_bytes();
    if b.is_empty() || b.len() > 128 || !b[0].is_ascii_alphanumeric() { return false; }
    let mut k = 1;
    while k < b.len() {
        let c = b[k];
        if !(c.is_ascii_alphanumeric() || c == b'_' || c == b'-') { return false; }
        k += 1;
    }
    true
}

/// `typeof count === 'number' && Number.isInteger(count) && count >= 1 && count <= 1e6` of a canonical number token
/// (an integer in that range is written as plain digits, KD-2).
fn chain_count(tape: &[Node], at: Option<usize>) -> Option<usize> {
    let v = at?;
    if tape[v].kind != Kind::Number { return None; }
    let b = tape[v].raw.as_bytes();
    let mut n: usize = 0;
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if !c.is_ascii_digit() { return None; }
        n = n * 10 + usize::from(c - b'0');
        if n > CHAIN_COUNT_MAX { return None; }
        k += 1;
    }
    if n < 1 { return None; }
    Some(n)
}

/// `ai` of a remote root: `{ sessionTitle? }`.
pub struct RemoteAi { pub session_title: Option<String> }

/// `SentFromRoot`.
pub enum Root {
    Local { scheduled: bool, remote_run: bool },
    Remote { device_id: String, device_name: Option<String>, ai: Option<RemoteAi> },
}

/// `SentFrom`.
pub enum SentFrom {
    Ai { session_id: String, turn_id: String, session_title: Option<String>, chain_id: String, chain_count: usize, root: Root },
    Root(Root),
}

/// `readRoot(value)` of node `at`.
fn read_root(tape: &[Node], at: Option<usize>) -> Option<Root> {
    if !is_record(tape, at) { return None; }
    let via = get(tape, at, "via");
    if text_is(tape, via, "local") {
        return Some(Root::Local { scheduled: is_true(tape, get(tape, at, "scheduled")), remote_run: is_true(tape, get(tape, at, "remoteRun")) });
    }
    if !text_is(tape, via, "remote") { return None; }
    let device_id = string_of(tape, get(tape, at, "deviceId"))?;
    if device_id.is_empty() || !units_within(&device_id, DEVICE_TEXT_MAX) { return None; }
    let name_at = get(tape, at, "deviceName");
    let mut device_name = None;
    if name_at.is_some() {
        let name = string_of(tape, name_at)?;
        if !units_within(&name, DEVICE_TEXT_MAX) { return None; }
        device_name = Some(name);
    }
    let ai_at = get(tape, at, "ai");
    let mut ai = None;
    if is_record(tape, ai_at) {
        let title = string_of(tape, get(tape, ai_at, "sessionTitle")).filter(|t| units_within(t, REMOTE_AI_TITLE_MAX));
        ai = Some(RemoteAi { session_title: title });
    }
    Some(Root::Remote { device_id, device_name, ai })
}

/// `readSentFrom(value)` of the JSON text `text`; `None` for `undefined` (and for text past the tape limits, KD-3).
pub fn read_sent_from(text: &str) -> Option<SentFrom> {
    let tape = read_tape(text)?;
    let at = Some(0);
    if is_record(&tape, at) && text_is(&tape, get(&tape, at, "via"), "ai") {
        let root = read_root(&tape, get(&tape, at, "root"))?;
        let session_at = get(&tape, at, "sessionId");
        let turn_at = get(&tape, at, "turnId");
        let chain_at = get(&tape, at, "chainId");
        if !id_ok(&tape, session_at) || !id_ok(&tape, turn_at) || !id_ok(&tape, chain_at) { return None; }
        let chain_count = chain_count(&tape, get(&tape, at, "chainCount"))?;
        let title_at = get(&tape, at, "sessionTitle");
        let mut session_title = None;
        if title_at.is_some() {
            let title = string_of(&tape, title_at)?;
            if !units_within(&title, SESSION_TITLE_MAX) { return None; }
            session_title = Some(title);
        }
        return Some(SentFrom::Ai {
            session_id: body(tape[session_at?].raw).to_string(), turn_id: body(tape[turn_at?].raw).to_string(), session_title,
            chain_id: body(tape[chain_at?].raw).to_string(), chain_count, root,
        });
    }
    read_root(&tape, at).map(SentFrom::Root)
}

// ---------------------------------------------------------------- deliveryOnly (:365-367), unattendedScreen (:370-372), sawExternal (:871-875)

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApprovalKind { Command, FileChange, Question, Elicitation, BrowserOrigin, BrowserHandoff, BrowserAction, McpTool, AppAction }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApprovalStatus { Pending, Accepted, Declined, Expired }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoImage { External, UserTab, Human, Limit, Dialog, Closed, Changed, Failed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActivityKind { Note, Reasoning, Plan, Command, FileChange, Tool, WebSearch, Image, Agent, Notice }

pub struct Approval { pub kind: ApprovalKind, pub status: ApprovalStatus }
pub struct BrowserStep { pub no_image: Option<NoImage> }
pub struct Activity { pub kind: ActivityKind }
/// A steer: `delivery?.length` (0 when missing).
pub struct Steer { pub delivery_count: usize }

/// The `Turn` fields these checks read; a missing array is empty, `has_delivery` is `!!turn.delivery`.
pub struct Turn {
    pub approvals: Vec<Approval>,
    pub steps: Vec<BrowserStep>,
    pub activity: Vec<Activity>,
    pub has_delivery: bool,
    pub prompt: String,
    pub attachment_count: usize,
    pub steers: Vec<Steer>,
}

/// `deliveryOnly(turn)`: a delivery, a blank prompt (JS `trim`) and no attachments.
fn delivery_only(turn: &Turn) -> bool {
    turn.has_delivery && trim_start(&turn.prompt, 0, turn.prompt.len()) == turn.prompt.len() && turn.attachment_count == 0
}

/// `unattendedScreen(turn)`: delivery only and no steer without a delivery.
pub fn unattended_screen(turn: &Turn) -> bool {
    if !delivery_only(turn) { return false; }
    let mut i = 0;
    while i < turn.steers.len() {
        if turn.steers[i].delivery_count == 0 { return false; }
        i += 1;
    }
    true
}

/// `sawExternal(turn)`: an accepted browser-origin approval, an external page step or a web search.
pub fn saw_external(turn: &Turn) -> bool {
    let mut i = 0;
    while i < turn.approvals.len() {
        let a = &turn.approvals[i];
        if a.kind == ApprovalKind::BrowserOrigin && a.status == ApprovalStatus::Accepted { return true; }
        i += 1;
    }
    i = 0;
    while i < turn.steps.len() {
        if turn.steps[i].no_image == Some(NoImage::External) { return true; }
        i += 1;
    }
    i = 0;
    while i < turn.activity.len() {
        if turn.activity[i].kind == ActivityKind::WebSearch { return true; }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- LEAN (:384), leanResultOf (:416-420)

/// What `leanResultOf` hands back.
pub enum LeanOut {
    /// Not a lean snapshot: the host keeps the same value.
    Same,
    /// `{ ok: true, sessionId?, ...rest }` (JSON text, KD-1 member order).
    Lean(String),
}

/// A truthy JSON value token (canonical: `0` is the only zero, KD-2).
fn truthy(node: Node) -> bool {
    match node.kind {
        Kind::Null => false,
        Kind::Bool => node.raw == "true",
        Kind::Number => node.raw != "0",
        Kind::Text => node.raw.len() > 2,
        _ => true,
    }
}

/// `leanResultOf(result)` of the JSON text `text` (`Same` also for text past the tape limits, KD-3: the host keeps it).
pub fn lean_result_of(text: &str) -> LeanOut {
    let Some(tape) = read_tape(text) else { return LeanOut::Same; };
    let at = Some(0);
    if !is_record(&tape, at) || !is_true(&tape, get(&tape, at, "__leanSnapshot")) { return LeanOut::Same; }
    let session = get(&tape, at, "session");
    let mut out = String::with_capacity(text.len() + 16);
    out.push_str("{\"ok\":true");
    if is_record(&tape, session) {
        if let Some(id) = get(&tape, session, "id") {
            if truthy(tape[id]) { out.push_str(",\"sessionId\":"); out.push_str(tape[id].raw); }
        }
    }
    let mut j = 1;
    while j < tape[0].next {
        let key = tape[j].raw;
        if !key_is(key, "__leanSnapshot") && !key_is(key, "session") {
            out.push(',');
            out.push_str(key);
            out.push(':');
            out.push_str(tape[j + 1].raw);
        }
        j = tape[j + 1].next;
    }
    out.push('}');
    LeanOut::Lean(out)
}

// ---------------------------------------------------------------- limitedWithMergeNextStep (:857-860)

/// The members of the limited text `t` still open for one more member: `{..members,` for a non-empty object, `{` for
/// `{}` and for a null / boolean / number value (their spread is empty).
fn open_object(out: &mut String, t: &str) {
    if t.len() > 2 && t.as_bytes()[0] == b'{' {
        out.push_str(&t[..t.len() - 1]);
        out.push(',');
    } else {
        out.push('{');
    }
}

/// `limitedWithMergeNextStep(value, bytes, extra, language, attach, redact)`: the `limited` text, with the host's
/// redacted guide as the last `nextStep` member when `attach` (KD-1 for a `nextStep` already there; KD-5 domain).
pub fn limited_with_merge_next_step(value: &str, bytes: usize, extra: &str, guide: &str, attach: bool) -> String {
    let text = limited(value, bytes, extra);
    if !attach { return text; }
    let mut out = String::with_capacity(text.len() + escaped_len(guide) + 16);
    open_object(&mut out, &text);
    out.push_str("\"nextStep\":");
    push_quoted(&mut out, guide);
    out.push('}');
    out
}

// ---------------------------------------------------------------- outcomeDetailI18n (:952-955), isWireText (wire.ts 39-46)

/// Longest WireText key (UTF-16 units).
const WIRE_KEY_MAX: usize = 200;

/// `isWireText(value)` of node `at` (phonequeue `is_wire_text` rules, read off the tape).
fn is_wire_text(tape: &[Node], at: Option<usize>) -> bool {
    if !is_record(tape, at) { return false; }
    match string_of(tape, get(tape, at, "key")) {
        Some(key) => { if key.is_empty() || !units_within(&key, WIRE_KEY_MAX) { return false; } }
        None => return false,
    }
    let Some(args) = get(tape, at, "args") else { return true; };
    if tape[args].kind != Kind::Object { return false; }
    let mut j = args + 1;
    while j < tape[args].next {
        if !matches!(tape[j + 1].kind, Kind::Text | Kind::Number) { return false; }
        j = tape[j + 1].next;
    }
    true
}

/// The string node `at` has text that is not all JS whitespace.
fn has_text(tape: &[Node], at: Option<usize>) -> bool {
    match string_of(tape, at) { Some(m) => trim_start(&m, 0, m.len()) < m.len(), None => false }
}

/// `outcomeDetailI18n(result)` of the JSON text `text`: the `messageI18n` JSON text, or `None` for `undefined`.
pub fn outcome_detail_i18n(text: &str) -> Option<String> {
    let tape = read_tape(text)?;
    let at = Some(0);
    if !is_record(&tape, at) { return None; }
    if !has_text(&tape, get(&tape, at, "message")) { return None; }
    let wire = get(&tape, at, "messageI18n");
    if !is_wire_text(&tape, wire) { return None; }
    if let Some(c) = get(&tape, at, "conflicts") {
        if tape[c].kind == Kind::Array && tape[c].next > c + 1 { return None; }
    }
    Some(tape[wire?].raw.to_string())
}
