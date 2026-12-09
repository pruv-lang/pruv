//! LMAP-WF hand Rust: Lair 3a86c2288 src/backend/github.ts `storedPr` pick (1324-1325), `checkLogPage` (1333-1346, with
//! src/backend/requests/ai-result.ts `AI_RESULT_BYTES` 5, `bytesOf` 7, `largestFit` 22-33, `alignOffset` 38-41, `fitSlice`
//! 64-76), `text` (420), `cut` (1401-1404), `lineOf` (1405), the `readThreads` node walk (1415-1430) and the
//! `readPrReviews` review loop (1446-1451, after ghJson's `JSON.parse`, 170-171). The host passes the gh stdout text and
//! the stored values; texts are UTF-8 `str`, offsets in UTF-16 units as in JS.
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

// ---------------------------------------------------------------- ghwatch (LMAP-VB): JS whitespace, UTF-16 cut, cut_review

/// `REVIEW_TEXT_CHARS`.
const REVIEW_TEXT_CHARS: usize = 4000;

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

pub struct Cut { pub body: String, pub truncated: bool }

/// `cut` (:1401-1404) of a string: the first 4000 UTF-16 units and whether more were there (ghwatch `cut_review`).
fn cut_review(value: &str) -> Cut {
    let n: usize = value.len();
    if !units_over(value, 0, n, REVIEW_TEXT_CHARS) { return Cut { body: value.to_string(), truncated: false }; }
    let p: usize = units_prefix(value, REVIEW_TEXT_CHARS);
    Cut { body: value[..p].to_string(), truncated: true }
}

// ---------------------------------------------------------------- pageshrink (LMAP-VY): ai-result fit helpers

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
/// as its second argument (JS writes it `\udxxx`); the result never ends inside a pair.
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

// ---------------------------------------------------------------- new: storedPr pick (:1324-1325)

/// A stored PR record: its number and `lastCheckedAt` (`None` when missing; `text()` makes it `''`).
pub struct StoredPr { pub number: i64, pub last_checked_at: Option<String> }

/// `text(a.lastCheckedAt) > text(b.lastCheckedAt)` in byte order (README KD-1: `localeCompare` on the ISO stamp domain).
fn later(a: &StoredPr, b: &StoredPr) -> bool {
    match (&a.last_checked_at, &b.last_checked_at) {
        (None, _) => false,
        (Some(x), None) => !x.is_empty(),
        (Some(x), Some(y)) => x.as_str() > y.as_str(),
    }
}

/// `.filter(number).sort(lastCheckedAt descending)[0]`: one walk keeping the first record with the greatest stamp
/// (the stable sort keeps store order among ties). `None` when no record has the number.
pub fn stored_pr(prs: &[StoredPr], number: i64) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (i, pr) in prs.iter().enumerate() {
        if pr.number != number { continue; }
        match best {
            None => best = Some(i),
            Some(b) => if later(pr, &prs[b]) { best = Some(i); },
        }
    }
    best
}

// ---------------------------------------------------------------- new: checkLogPage (:1333-1346)

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CheckKind { CheckRun, StatusContext }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Required { Yes, No, Unknown }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bucket { Pass, Fail, Pending, Cancel, Skip, Unknown }

/// A stored `GithubCheck` (optional fields `None` when absent).
pub struct GhCheck {
    pub kind: CheckKind, pub name: String, pub workflow: Option<String>, pub status: Option<String>,
    pub conclusion: Option<String>, pub state: Option<String>, pub url: Option<String>, pub started_at: Option<String>,
    pub completed_at: Option<String>, pub run_id: Option<String>, pub job_id: Option<String>, pub head_oid: Option<String>,
    pub required: Required, pub bucket: Bucket,
}

fn kind_text(k: CheckKind) -> &'static str { match k { CheckKind::CheckRun => "check-run", CheckKind::StatusContext => "status-context" } }
fn bucket_text(b: Bucket) -> &'static str {
    match b { Bucket::Pass => "pass", Bucket::Fail => "fail", Bucket::Pending => "pending", Bucket::Cancel => "cancel", Bucket::Skip => "skip", Bucket::Unknown => "unknown" }
}
fn required_text(r: Required) -> &'static str { match r { Required::Yes => "true", Required::No => "false", Required::Unknown => "\"unknown\"" } }

/// `,"name":"value"` when the field is present.
fn push_opt(out: &mut String, name: &str, value: &Option<String>) {
    if let Some(v) = value {
        out.push_str(name);
        push_quoted(out, v);
    }
}

/// The page text up to the offset value: `{"kind":"log","check":JSON.stringify(check),"offset":` (written once).
fn page_head(check: &GhCheck) -> String {
    let mut out = String::with_capacity(256 + check.name.len());
    out.push_str("{\"kind\":\"log\",\"check\":{\"kind\":\"");
    out.push_str(kind_text(check.kind));
    out.push_str("\",\"name\":");
    push_quoted(&mut out, &check.name);
    push_opt(&mut out, ",\"workflow\":", &check.workflow);
    push_opt(&mut out, ",\"status\":", &check.status);
    push_opt(&mut out, ",\"conclusion\":", &check.conclusion);
    push_opt(&mut out, ",\"state\":", &check.state);
    push_opt(&mut out, ",\"url\":", &check.url);
    push_opt(&mut out, ",\"startedAt\":", &check.started_at);
    push_opt(&mut out, ",\"completedAt\":", &check.completed_at);
    push_opt(&mut out, ",\"runId\":", &check.run_id);
    push_opt(&mut out, ",\"jobId\":", &check.job_id);
    push_opt(&mut out, ",\"headOid\":", &check.head_oid);
    out.push_str(",\"required\":");
    out.push_str(required_text(check.required));
    out.push_str(",\"bucket\":\"");
    out.push_str(bucket_text(check.bucket));
    out.push_str("\"},\"offset\":");
    out
}

/// `\udxxx` for a lone surrogate unit.
fn push_unit(out: &mut String, unit: u32) {
    out.push_str("\\u");
    for shift in [12, 8, 4, 0] { out.push(hex_digit(((unit >> shift) & 15) as u8)); }
}

/// The page facts that stay the same for every probe.
pub struct Log<'a> { head: &'a str, total: usize, redactions: usize, truncated: bool }

/// `JSON.stringify(build(start)(body, end))`: `lead` / `tail` are a lone low / high surrogate at the body's ends
/// (a probe cut inside a pair; JS writes them `\udxxx`).
fn page(log: &Log, start: usize, end: usize, body: &str, lead: Option<u32>, tail: Option<u32>) -> String {
    let mut out = String::with_capacity(log.head.len() + body.len() + 160);
    out.push_str(log.head);
    out.push_str(&start.to_string());
    out.push_str(",\"end\":");
    out.push_str(&end.to_string());
    out.push_str(",\"textTotal\":");
    out.push_str(&log.total.to_string());
    if end < log.total {
        out.push_str(",\"nextOffset\":");
        out.push_str(&end.to_string());
    }
    out.push_str(",\"text\":\"");
    if let Some(u) = lead { push_unit(&mut out, u); }
    push_escaped(&mut out, body);
    if let Some(u) = tail { push_unit(&mut out, u); }
    out.push_str("\",\"redactions\":");
    out.push_str(&log.redactions.to_string());
    out.push_str(if log.truncated { ",\"truncatedByLimit\":true}" } else { ",\"truncatedByLimit\":false}" });
    out
}

/// The byte position `count` UTF-16 units before the end of `text`, and whether the cut falls inside a surrogate pair
/// (the position is then the end of that 4-byte char: the slice starts with its lone low surrogate).
fn unit_back(text: &str, count: usize) -> (usize, bool) {
    let b: &[u8] = text.as_bytes();
    let mut pos: usize = b.len();
    let mut left: usize = count;
    let mut i: usize = b.len();
    while left > 0 && i > 0 {
        i -= 1;
        let c: u8 = b[i];
        if c >= 128 && c < 192 { continue; }
        let w: usize = if c >= 240 { 2 } else { 1 };
        if w > left { return (pos, true); }
        left -= w;
        pos = i;
    }
    (pos, false)
}

/// The low surrogate of the 4-byte char ending at byte `end`.
fn low_surrogate(text: &str, end: usize) -> u32 {
    let cp = text[end - 4..].chars().next().map_or(0, u32::from);
    0xdc00 + ((cp - 0x10000) & 0x3ff)
}

/// `checkLogPage(log, offset)` as its `JSON.stringify` text. `masked` is never empty (README KD-3); `offset` is the
/// host's `offsetOf` value (a safe integer, never negative).
pub fn check_log_page(check: &GhCheck, masked: &str, redactions: usize, truncated_by_limit: bool, offset: Option<i64>) -> String {
    let head = page_head(check);
    let total = units(masked);
    let log = Log { head: &head, total, redactions, truncated: truncated_by_limit };
    let (start, at) = match offset {
        None => {
            let size = largest_fit(total.min(AI_RESULT_BYTES), |count| {
                let (pos, inside) = unit_back(masked, count);
                let lead = if inside { Some(low_surrogate(masked, pos)) } else { None };
                page(&log, total - count, total, &masked[pos..], lead, None).len() <= AI_RESULT_BYTES
            }, 1);
            let (pos, inside) = unit_back(masked, size);
            (total - size + usize::from(inside), pos)
        }
        Some(o) => {
            let mut asked: usize = 0;
            if o > 0 { asked = (o as u64).min(total as u64) as usize; }
            align_offset(masked, asked)
        }
    };
    let (body, end) = fit_slice(masked, start, at, total, |body, lone, end| page(&log, start, end, body, None, lone));
    page(&log, start, end, body, None, None)
}

// ---------------------------------------------------------------- new: readThreads node walk (:1415-1430), readPrReviews loop (:1446-1451)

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

/// `text(value)`: the string value, or `''`.
fn text_of(tape: &[Node], at: Option<usize>) -> String {
    match at {
        Some(v) if tape[v].kind == Kind::Text => {
            let b = body(tape[v].raw);
            if has_escape(b) { decode(b) } else { b.to_string() }
        }
        _ => String::new(),
    }
}

/// `cut(value)`: `text(value)` cut to 4000 UTF-16 units.
fn cut_of(tape: &[Node], at: Option<usize>) -> Cut {
    match at {
        Some(v) if tape[v].kind == Kind::Text => {
            let b = body(tape[v].raw);
            if has_escape(b) { cut_review(&decode(b)) } else { cut_review(b) }
        }
        _ => Cut { body: String::new(), truncated: false },
    }
}

/// `lineOf(value)`: the number when it is an integer token (README KD-2).
fn line_of(tape: &[Node], at: Option<usize>) -> Option<i64> {
    safe_int(tape[at?])
}

/// `value === true`.
fn is_true(tape: &[Node], at: Option<usize>) -> bool {
    match at { Some(v) => tape[v].kind == Kind::Bool && tape[v].raw == "true", None => false }
}

/// `!x || typeof x !== 'object'` is false: an object or an array.
fn is_record(tape: &[Node], at: usize) -> bool { matches!(tape[at].kind, Kind::Object | Kind::Array) }

pub struct Comment { pub author: String, pub body: String, pub truncated: bool, pub url: String, pub created_at: String }
pub struct Thread {
    pub path: String, pub line: Option<i64>, pub original_line: Option<i64>, pub resolved: bool, pub outdated: bool,
    pub comments: Vec<Comment>,
}
/// How far the walk got: the text is not JSON (`JSON.parse` throws), `nodes` is not an array, or the threads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Read { Unparsed, NoNodes, Nodes }
/// `first_error` is `parsed.errors[0].message` when `read` is `NoNodes` and it is a non-empty string (README KD-4).
pub struct ThreadsRead { pub read: Read, pub first_error: Option<String>, pub threads: Vec<Thread> }

/// `parsed?.errors?.[0]?.message` when it is a non-empty string.
fn first_error(tape: &[Node]) -> Option<String> {
    let errors = get(tape, Some(0), "errors")?;
    let first = match tape[errors].kind {
        Kind::Array => if errors + 1 < tape[errors].next { Some(errors + 1) } else { None },
        _ => get(tape, Some(errors), "0"),
    };
    let message = get(tape, first, "message")?;
    if tape[message].kind != Kind::Text { return None; }
    let m = text_of(tape, Some(message));
    if m.is_empty() { None } else { Some(m) }
}

/// One review thread from the node `at` (an object or an array).
fn thread_of(tape: &[Node], at: usize) -> Thread {
    let node = Some(at);
    let mut comments: Vec<Comment> = Vec::new();
    let list = get(tape, get(tape, node, "comments"), "nodes");
    if let Some(l) = list {
        if tape[l].kind == Kind::Array {
            let mut j = l + 1;
            while j < tape[l].next {
                if is_record(tape, j) {
                    let item = Some(j);
                    let cut = cut_of(tape, get(tape, item, "body"));
                    comments.push(Comment {
                        author: text_of(tape, get(tape, get(tape, item, "author"), "login")),
                        body: cut.body, truncated: cut.truncated,
                        url: text_of(tape, get(tape, item, "url")),
                        created_at: text_of(tape, get(tape, item, "createdAt")),
                    });
                }
                j = tape[j].next;
            }
        }
    }
    Thread {
        path: text_of(tape, get(tape, node, "path")),
        line: line_of(tape, get(tape, node, "line")),
        original_line: line_of(tape, get(tape, node, "originalLine")),
        resolved: is_true(tape, get(tape, node, "isResolved")),
        outdated: is_true(tape, get(tape, node, "isOutdated")),
        comments,
    }
}

/// `readThreads` after `ghRun`: `JSON.parse(stdout)`, `parsed?.data?.repository?.pullRequest?.reviewThreads?.nodes`
/// and the walk over the nodes.
pub fn read_threads(stdout: &str) -> ThreadsRead {
    let Some(tape) = read_tape(stdout) else { return ThreadsRead { read: Read::Unparsed, first_error: None, threads: Vec::new() } };
    let root = Some(0);
    let nodes = get(&tape, get(&tape, get(&tape, get(&tape, get(&tape, root, "data"), "repository"), "pullRequest"), "reviewThreads"), "nodes");
    let Some(n) = nodes.filter(|&n| tape[n].kind == Kind::Array) else {
        return ThreadsRead { read: Read::NoNodes, first_error: first_error(&tape), threads: Vec::new() };
    };
    let mut threads: Vec<Thread> = Vec::new();
    let mut j = n + 1;
    while j < tape[n].next {
        if is_record(&tape, j) { threads.push(thread_of(&tape, j)); }
        j = tape[j].next;
    }
    ThreadsRead { read: Read::Nodes, first_error: None, threads }
}

pub struct Review { pub author: String, pub state: String, pub body: String, pub truncated: bool, pub submitted_at: String, pub url: Option<String> }

/// `text(value).trim()` is not empty.
fn has_text(tape: &[Node], at: Option<usize>) -> bool {
    match at {
        Some(v) if tape[v].kind == Kind::Text => {
            let b = body(tape[v].raw);
            if has_escape(b) { let d = decode(b); trim_start(&d, 0, d.len()) < d.len() } else { trim_start(b, 0, b.len()) < b.len() }
        }
        _ => false,
    }
}

/// `readPrReviews` after `ghJson`: `JSON.parse(stdout)` (`None` when it throws) and the loop over
/// `value?.reviews` keeping the reviews with text.
pub fn read_reviews(stdout: &str) -> Option<Vec<Review>> {
    let tape = read_tape(stdout)?;
    let mut reviews: Vec<Review> = Vec::new();
    let Some(list) = get(&tape, Some(0), "reviews").filter(|&l| tape[l].kind == Kind::Array) else { return Some(reviews) };
    let mut j = list + 1;
    while j < tape[list].next {
        let item = Some(j);
        if is_record(&tape, j) && has_text(&tape, get(&tape, item, "body")) {
            let cut = cut_of(&tape, get(&tape, item, "body"));
            let url = text_of(&tape, get(&tape, item, "url"));
            reviews.push(Review {
                author: text_of(&tape, get(&tape, get(&tape, item, "author"), "login")),
                state: text_of(&tape, get(&tape, item, "state")),
                body: cut.body, truncated: cut.truncated,
                submitted_at: text_of(&tape, get(&tape, item, "submittedAt")),
                url: if url.is_empty() { None } else { Some(url) },
            });
        }
        j = tape[j].next;
    }
    Some(reviews)
}
