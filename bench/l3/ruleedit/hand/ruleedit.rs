// LMAP-BG hand Rust: the pure text helpers of src/backend/migrate/work-rules.ts (lines 78 and 83-146) at Lair dc75b4738.
// Strings are UTF-8 and read as bytes; every cut point is an ASCII byte, the 3-byte BOM or a code point lead byte.
// `normalizeBody`, `findBlock` and `RULES_END` come from src/backend/common-rules.ts: the section "common-rules.ts"
// below (first copied from bench/l3/rulesblock, LMAP-AB, now in this folder's own shape). `findBlock` is
// `split_lines(text, split_bom(text))` + `find_in`; the callers here keep the line bounds, so they call those two
// themselves. `blockHash` / `hash12` is not reached.
// JS `trim()` and `\s` read ASCII whitespace only here (KD-1, spec judge).

pub const RULES_END: &str = "<!-- lair:rules:end -->";
pub const EXCERPT_LIMIT: usize = 200;

// ------------------------------------------------------------------ common-rules.ts
/// One line of a text as byte bounds (the line break excluded).
pub struct Line {
    pub start: usize,
    pub end: usize,
}

pub struct RulesBlock {
    pub start_line: usize,
    pub end_line: usize,
    pub marker_hash: String,
    pub body: String,
    pub start_text: String,
    pub end_text: String,
}

/// What findBlock finds: nothing, the one block, or why the markers are broken.
pub enum BlockFind {
    Absent,
    Found(RulesBlock),
    Multiple,
    Nested,
    NoEnd,
}

fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

fn is_hex(b: u8) -> bool {
    (b >= 48 && b <= 57) || (b >= 97 && b <= 102)
}

fn is_word(b: u8) -> bool {
    (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 95
}

// Bytes `t[at..hi]` start with `p`.
fn has_at(t: &[u8], at: usize, hi: usize, p: &[u8]) -> bool {
    at + p.len() <= hi && &t[at..at + p.len()] == p
}

pub fn normalize_body(body: &str) -> String {
    let b = body.as_bytes();
    let mut end = b.len();
    while end > 0 && (b[end - 1] == 10 || b[end - 1] == 13) {
        end -= 1;
    }
    let mut out = String::with_capacity(end);
    let mut start = 0;
    let mut i = 0;
    while i < end {
        if b[i] == 13 {
            out.push_str(&body[start..i]);
            out.push('\n');
            if i + 1 < end && b[i + 1] == 10 {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    out.push_str(&body[start..end]);
    out
}

fn split_bom(text: &str) -> usize {
    if has_at(text.as_bytes(), 0, text.len(), b"\xEF\xBB\xBF") { 3 } else { 0 }
}

// newlineOf (common-rules.ts and work-rules.ts have the same body): true for CRLF.
fn newline_of(text: &str) -> bool {
    let b = text.as_bytes();
    let mut crlf = 0;
    let mut lf = 0;
    let mut next = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] == 10 {
            if i > 0 && b[i - 1] == 13 {
                crlf += 1;
            } else if i == 0 || i > next {
                lf += 1;
                next = i + 1;
            }
        }
        i += 1;
    }
    crlf > lf
}

fn split_lines(text: &str, from: usize) -> Vec<Line> {
    let b = text.as_bytes();
    let mut lines: Vec<Line> = Vec::with_capacity(8);
    let mut start = from;
    let mut i = from;
    while i < b.len() {
        if b[i] == 10 || b[i] == 13 {
            lines.push(Line { start, end: i });
            if b[i] == 13 && i + 1 < b.len() && b[i + 1] == 10 {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    lines.push(Line { start, end: b.len() });
    lines
}

fn trim_is(text: &str, lo: usize, hi: usize, want: &str) -> bool {
    let b = text.as_bytes();
    let mut a = lo;
    let mut z = hi;
    while a < z && is_space(b[a]) {
        a += 1;
    }
    while z > a && is_space(b[z - 1]) {
        z -= 1;
    }
    &b[a..z] == want.as_bytes()
}

fn match_start(text: &str, lo: usize, hi: usize) -> Option<usize> {
    let b = text.as_bytes();
    if !has_at(b, lo, hi, b"<!--") {
        return None;
    }
    let mut p = lo + 4;
    while p < hi && is_space(b[p]) {
        p += 1;
    }
    if !has_at(b, p, hi, b"lair:rules:start") {
        return None;
    }
    p += 16;
    let mut n = p;
    while n < hi && is_space(b[n]) {
        n += 1;
    }
    if n == p || !has_at(b, n, hi, b"v1") {
        return None;
    }
    p = n + 2;
    n = p;
    while n < hi && is_space(b[n]) {
        n += 1;
    }
    if n == p || !has_at(b, n, hi, b"hash=") {
        return None;
    }
    let h = n + 5;
    let mut k = 0;
    while k < 12 {
        if h + k >= hi || !is_hex(b[h + k]) {
            return None;
        }
        k += 1;
    }
    let after = h + 12;
    if after < hi && is_word(b[after]) {
        return None;
    }
    let mut z = hi;
    while z > after && is_space(b[z - 1]) {
        z -= 1;
    }
    if z < after + 3 || !has_at(b, z - 3, hi, b"-->") {
        return None;
    }
    let mut q = after;
    while q + 6 <= z {
        if b[q] == 0xE2 && b[q + 1] == 0x80 && (b[q + 2] == 0xA8 || b[q + 2] == 0xA9) {
            return None;
        }
        q += 1;
    }
    Some(h)
}

fn join_body(text: &str, lines: &[Line], start: usize, end: usize) -> String {
    let mut last = end;
    while last > start && lines[last - 1].start == lines[last - 1].end {
        last -= 1;
    }
    let mut cap = 0;
    let mut k = start;
    while k < last {
        cap += lines[k].end - lines[k].start + 1;
        k += 1;
    }
    let mut out = String::with_capacity(cap);
    k = start;
    while k < last {
        if k > start {
            out.push('\n');
        }
        out.push_str(&text[lines[k].start..lines[k].end]);
        k += 1;
    }
    out
}

/// findBlock: the one block, or why there is none.
#[allow(dead_code)]
pub fn find_block(text: &str) -> BlockFind {
    let lines = split_lines(text, split_bom(text));
    find_in(text, &lines)
}

// The first start marker decides: its end line, then no other start marker may follow.
fn find_in(text: &str, lines: &[Line]) -> BlockFind {
    let n = lines.len();
    let mut i = 0;
    while i < n {
        let first = &lines[i];
        if let Some(h) = match_start(text, first.start, first.end) {
            let mut end = n;
            let mut j = i + 1;
            while j < n {
                let line = &lines[j];
                if match_start(text, line.start, line.end).is_some() {
                    return BlockFind::Nested;
                }
                if trim_is(text, line.start, line.end, RULES_END) {
                    end = j;
                    break;
                }
                j += 1;
            }
            if end == n {
                return BlockFind::NoEnd;
            }
            let mut k = end + 1;
            while k < n {
                let line = &lines[k];
                if match_start(text, line.start, line.end).is_some() {
                    return BlockFind::Multiple;
                }
                k += 1;
            }
            let last = &lines[end];
            return BlockFind::Found(RulesBlock {
                start_line: i,
                end_line: end,
                marker_hash: String::from(&text[h..h + 12]),
                body: join_body(text, lines, i + 1, end),
                start_text: String::from(&text[first.start..first.end]),
                end_text: String::from(&text[last.start..last.end]),
            });
        }
        i += 1;
    }
    BlockFind::Absent
}

fn push_lines(out: &mut String, text: &str, lines: &[Line], a: usize, b: usize, nl: &str, sep: bool) {
    let mut k = a;
    while k < b {
        if sep || k > a {
            out.push_str(nl);
        }
        out.push_str(&text[lines[k].start..lines[k].end]);
        k += 1;
    }
}

// ------------------------------------------------------------------ work-rules.ts
extern "C" {
    fn memchr(s: *const u8, c: i32, n: usize) -> *const u8;
}

// The first index in a[lo..hi] holding byte c, or hi (C `memchr`, as Pruv `find_byte` emits it: R-6g5-3a).
fn find_byte(a: &[u8], c: u8, lo: usize, hi: usize) -> usize {
    if lo >= hi {
        return hi;
    }
    let s = &a[lo..hi];
    let p = unsafe { memchr(s.as_ptr(), c as i32, s.len()) };
    if p.is_null() { hi } else { lo + (p as usize - s.as_ptr() as usize) }
}

// hay.includes(nd): candidates at each first byte of nd (memchr), then a byte compare.
fn includes(hay: &str, nd: &str) -> bool {
    let h = hay.as_bytes();
    let n = nd.as_bytes();
    if n.len() == 0 {
        return true;
    }
    if n.len() > h.len() {
        return false;
    }
    let last = h.len() - n.len();
    let mut i = find_byte(h, n[0], 0, last + 1);
    while i <= last {
        if &h[i..i + n.len()] == n {
            return true;
        }
        i = find_byte(h, n[0], i + 1, last + 1);
    }
    false
}

// text.trim() === '' (ASCII trim, KD-1).
fn is_blank(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !is_space(b[i]) {
            return false;
        }
        i += 1;
    }
    true
}

/// newlineOf: true when the file's newline is CRLF.
pub fn newline_crlf(text: &str) -> bool {
    newline_of(text)
}

/// lineCount: 0 for '', else the parts of split(/\r\n|\n|\r/) after one trailing break is removed.
pub fn line_count(text: &str) -> usize {
    let b = text.as_bytes();
    if b.len() == 0 {
        return 0;
    }
    let mut end = b.len();
    if end >= 2 && b[end - 2] == 13 && b[end - 1] == 10 {
        end -= 2;
    } else if b[end - 1] == 10 || b[end - 1] == 13 {
        end -= 1;
    }
    let mut n = 1;
    let mut i = 0;
    while i < end {
        if b[i] == 13 {
            if i + 1 < end && b[i + 1] == 10 {
                i += 1;
            }
            n += 1;
        } else if b[i] == 10 {
            n += 1;
        }
        i += 1;
    }
    n
}

/// flat: CRLF / CR -> LF, then trim (ASCII, KD-1). The trim bounds are found first (CR and LF are both trimmed),
/// so the result is built once.
pub fn flat(text: &str) -> String {
    let b = text.as_bytes();
    let mut a = 0;
    let mut z = b.len();
    while a < z && is_space(b[a]) {
        a += 1;
    }
    while z > a && is_space(b[z - 1]) {
        z -= 1;
    }
    let mut out = String::with_capacity(z - a);
    let mut start = a;
    let mut i = find_byte(b, 13, a, z);
    while i < z {
        out.push_str(&text[start..i]);
        out.push('\n');
        if i + 1 < z && b[i + 1] == 10 {
            i += 1;
        }
        start = i + 1;
        i = find_byte(b, 13, start, z);
    }
    out.push_str(&text[start..z]);
    out
}

/// contains: body is not blank and flat(haystack) includes flat(body).
pub fn contains(haystack: &str, body: &str) -> bool {
    if is_blank(body) {
        return false;
    }
    let h = flat(haystack);
    let b = flat(body);
    includes(&h, &b)
}

// commentOf refuses a path holding CR, LF or `-->`.
fn comment_ok(from: &str) -> bool {
    let b = from.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == 10 || b[i] == 13 {
            return false;
        }
        if b[i] == 45 && i + 2 < b.len() && b[i + 1] == 45 && b[i + 2] == 62 {
            return false;
        }
        i += 1;
    }
    true
}

fn push_comment(out: &mut String, from: &str) {
    out.push_str("<!-- from ");
    out.push_str(from);
    out.push_str(" -->");
}

/// commentOf: `<!-- from <from> -->`, or None.
pub fn comment_of(from: &str) -> Option<String> {
    if !comment_ok(from) {
        return None;
    }
    let mut out = String::with_capacity(from.len() + 14);
    push_comment(&mut out, from);
    Some(out)
}

// The end of the leading run of lines holding only spaces / tabs (/^(?:[ \t]*\n)+/).
fn lead_blank(s: &str) -> usize {
    let b = s.as_bytes();
    let mut p = 0;
    let mut q = 0;
    while q < b.len() {
        if b[q] == 32 || b[q] == 9 {
            q += 1;
        } else if b[q] == 10 {
            q += 1;
            p = q;
        } else {
            break;
        }
    }
    p
}

/// bodyOf: normalizeBody, then the leading blank lines dropped.
pub fn body_of(text: &str) -> String {
    let n = normalize_body(text);
    let p = lead_blank(&n);
    if p == 0 {
        return n;
    }
    String::from(&n[p..])
}

// The breaks in the trailing run of CR / LF (/(?:\r\n|\n|\r)*$/, then /\r\n|\n|\r/g counted).
fn trailing_breaks(text: &str) -> usize {
    let b = text.as_bytes();
    let mut s = b.len();
    while s > 0 && (b[s - 1] == 10 || b[s - 1] == 13) {
        s -= 1;
    }
    let mut n = 0;
    let mut i = s;
    while i < b.len() {
        if b[i] == 13 && i + 1 < b.len() && b[i + 1] == 10 {
            i += 1;
        }
        n += 1;
        i += 1;
    }
    n
}

// LF-text pushed with each LF as nl (`.split('\n').join(nl)`).
fn push_split(out: &mut String, text: &str, nl: &str) {
    let b = text.as_bytes();
    let mut start = 0;
    let mut i = find_byte(b, 10, 0, b.len());
    while i < b.len() {
        out.push_str(&text[start..i]);
        out.push_str(nl);
        start = i + 1;
        i = find_byte(b, 10, start, b.len());
    }
    out.push_str(&text[start..]);
}

/// appendPiece. `from` None is TS `undefined` (no comment); Some("") writes `<!-- from  -->`.
pub fn append_piece(before: &str, from: &Option<String>, piece: &str) -> String {
    let breaks = "\r\n";
    let cut = if newline_of(before) { 0 } else { 1 };
    let nl = &breaks[cut..];
    let from_len = match from {
        Some(f) => f.len(),
        None => 0,
    };
    let body = body_of(piece);
    let mut out = String::with_capacity(before.len() + from_len + 2 * body.len() + 24);
    if !is_blank(before) {
        out.push_str(before);
        let mut k = trailing_breaks(before);
        while k < 2 {
            out.push_str(nl);
            k += 1;
        }
    }
    if let Some(f) = from {
        if comment_ok(f) {
            push_comment(&mut out, f);
            out.push_str(nl);
        }
    }
    push_split(&mut out, &body, nl);
    out.push_str(nl);
    out
}

/// blockLinesOf: the lines of the managed block (text.split(LINE_BREAK) over the whole text, so line 0 keeps a BOM),
/// or an empty list.
pub fn block_lines_of(text: &str) -> Vec<String> {
    let bom = split_bom(text);
    let lines = split_lines(text, bom);
    let mut out: Vec<String> = Vec::new();
    if let BlockFind::Found(found) = find_in(text, &lines) {
        let mut k = found.start_line;
        while k <= found.end_line {
            let line = &lines[k];
            let lo = if k == 0 { 0 } else { line.start };
            out.push(String::from(&text[lo..line.end]));
            k += 1;
        }
    }
    out
}

// The block lines joined by nl (line 0 starts at 0, so it keeps a BOM, as text.split does).
fn push_block(out: &mut String, text: &str, lines: &[Line], bom: usize, s: usize, e: usize, nl: &str) {
    if s == 0 {
        out.push_str(&text[..bom]);
    }
    push_lines(out, text, lines, s, e + 1, nl, false);
}

/// replaceWithLink: the link line, then an empty line and the managed block when there is one.
pub fn replace_with_link(before: &str, line: &str) -> String {
    let breaks = "\r\n";
    let cut = if newline_of(before) { 0 } else { 1 };
    let nl = &breaks[cut..];
    let bom = split_bom(before);
    let lines = split_lines(before, bom);
    if let BlockFind::Found(found) = find_in(before, &lines) {
        // The block and the text after it (as the Pruv port: a bound its solver gets without line order transitivity).
        let span = before.len() - lines[found.start_line].start + bom;
        let mut out = String::with_capacity(line.len() + 2 * span + 6);
        out.push_str(line);
        out.push_str(nl);
        out.push_str(nl);
        push_block(&mut out, before, &lines, bom, found.start_line, found.end_line, nl);
        out.push_str(nl);
        return out;
    }
    let mut out = String::with_capacity(line.len() + 2);
    out.push_str(line);
    out.push_str(nl);
    out
}

/// keepBlockOnly: the managed block lines and a newline, or ''.
pub fn keep_block_only(before: &str) -> String {
    let bom = split_bom(before);
    let lines = split_lines(before, bom);
    if let BlockFind::Found(found) = find_in(before, &lines) {
        let breaks = "\r\n";
        let cut = if newline_of(before) { 0 } else { 1 };
        let nl = &breaks[cut..];
        // The block and the text after it (as the Pruv port: a bound its solver gets without line order transitivity).
        let span = before.len() - lines[found.start_line].start + bom;
        let mut out = String::with_capacity(2 * span + 2);
        push_block(&mut out, before, &lines, bom, found.start_line, found.end_line, nl);
        out.push_str(nl);
        return out;
    }
    String::new()
}

// /<!--\s*lair:rules:start/ (ASCII \s, KD-1): each `<` is a candidate (memchr).
fn has_start(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i = find_byte(b, 60, 0, b.len());
    while i < b.len() {
        if has_at(b, i, b.len(), b"<!--") {
            let mut p = i + 4;
            while p < b.len() && is_space(b[p]) {
                p += 1;
            }
            if has_at(b, p, b.len(), b"lair:rules:start") {
                return true;
            }
        }
        i = find_byte(b, 60, i + 1, b.len());
    }
    false
}

/// hasMarker: the text holds RULES_END or a start marker head.
pub fn has_marker(text: &str) -> bool {
    includes(text, RULES_END) || has_start(text)
}

/// HIDDEN match count: U+200B-200F, U+202A-202E, U+2060-2064, U+2066-2069, U+FEFF, U+E0000-E007F by their UTF-8
/// bytes (E2 80 8B-8F / AA-AE, E2 81 A0-A4 / A6-A9, EF BB BF, F3 A0 80-81 xx).
pub fn hidden_count(text: &str) -> usize {
    let b = text.as_bytes();
    let mut n = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == 0xE2 && i + 2 < b.len() {
            let d = b[i + 1];
            let e = b[i + 2];
            if (d == 0x80 && ((e >= 0x8B && e <= 0x8F) || (e >= 0xAA && e <= 0xAE)))
                || (d == 0x81 && ((e >= 0xA0 && e <= 0xA4) || (e >= 0xA6 && e <= 0xA9)))
            {
                n += 1;
            }
        } else if c == 0xEF && i + 2 < b.len() && b[i + 1] == 0xBB && b[i + 2] == 0xBF {
            n += 1;
        } else if c == 0xF3 && i + 2 < b.len() && b[i + 1] == 0xA0 && (b[i + 2] == 0x80 || b[i + 2] == 0x81) {
            n += 1;
        }
        i += 1;
    }
    n
}

/// excerptOf: the first EXCERPT_LIMIT code points of trim(body) (ASCII trim, KD-1). The TS cut at 2 * LIMIT UTF-16
/// units never binds: 399 units hold at least 200 code points, so a pair split at unit 400 is code point 201 or later.
pub fn excerpt_of(body: &str) -> String {
    let b = body.as_bytes();
    let mut a = 0;
    let mut z = b.len();
    while a < z && is_space(b[a]) {
        a += 1;
    }
    while z > a && is_space(b[z - 1]) {
        z -= 1;
    }
    let mut k = a;
    let mut points = 0;
    while k < z && points < EXCERPT_LIMIT {
        let mut q = k + 1;
        while q < z && (b[q] >= 128 && b[q] < 192) {
            q += 1;
        }
        k = q;
        points += 1;
    }
    String::from(&body[a..k])
}
