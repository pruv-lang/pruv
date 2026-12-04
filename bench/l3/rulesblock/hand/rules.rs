// LMAP-AB hand Rust: src/backend/common-rules.ts (whole file) at Lair 657ef63e.
// Strings are UTF-8 and read as bytes; every cut point is an ASCII byte (or the 3-byte BOM).
// Lines are kept as byte bounds into the text (`lines[2k]..lines[2k+1]` is line k), not as copied strings.
// Error codes are i64 (a thrown WireError in TS): FOUND / NONE are not errors, MULTIPLE / NESTED / NO_END are.
// The hash is the trusted extern `rulesha::hash12` (LMAPAB-G1), the same function the Pruv port calls.

pub const RULES_END: &str = "<!-- lair:rules:end -->";
pub const COMMON_RULES_LIMIT: i64 = 32 * 1024;

pub const FOUND: i64 = 0;
pub const NONE: i64 = 1;
pub const MULTIPLE: i64 = 2;
pub const NESTED: i64 = 3;
pub const NO_END: i64 = 4;

// One block, or the code that says why there is none. Owned fields (LMAPK-N1: Pruv cannot hold `str` fields in a
// result record, so hand Rust keeps the same owned shape).
pub struct RulesBlock {
    pub code: i64,
    pub start_line: usize,
    pub end_line: usize,
    pub marker_hash: String,
    pub body: String,
    pub start_text: String,
    pub end_text: String,
}

// ASCII whitespace as JS `\s` / `trim()` read it below U+0080 (non-ASCII spaces: KD-1).
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

fn is_hex(b: u8) -> bool {
    (b >= 48 && b <= 57) || (b >= 97 && b <= 102)
}

fn is_word(b: u8) -> bool {
    (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 95
}

// Bytes `t[at..]` start with `p`.
fn has_at(t: &[u8], at: usize, p: &[u8]) -> bool {
    at + p.len() <= t.len() && &t[at..at + p.len()] == p
}

/// normalizeBody: CRLF / CR -> LF, trailing LFs dropped. The trailing run of CR / LF bytes is cut first, so the
/// result is built once at its final length.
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

/// blockHash: SHA-256 of the normalized body, first 12 hex digits.
pub fn block_hash(body: &str) -> String {
    rulesha::hash12(&normalize_body(body))
}

// startMarker(hash) pushed onto `out`.
fn push_start_marker(out: &mut String, hash: &str) {
    out.push_str("<!-- lair:rules:start v1 hash=");
    out.push_str(hash);
    out.push_str(" — managed by Lair shared rules; edits here are reported as a conflict on the next apply -->");
}

// splitBom: the length of the leading U+FEFF (3 bytes) or 0.
fn split_bom(text: &str) -> usize {
    if has_at(text.as_bytes(), 0, b"\xEF\xBB\xBF") { 3 } else { 0 }
}

// newlineOf: true for CRLF. `lf` counts the matches of /(^|[^\r])\n/g as V8 finds them: a match takes the char
// before the LF, so an LF right after a counted LF is not counted.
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

// split(/\r\n|\n|\r/) of text[from..] as line bounds.
fn split_lines(text: &str, from: usize) -> Vec<usize> {
    let b = text.as_bytes();
    let mut lines: Vec<usize> = Vec::with_capacity(16);
    let mut start = from;
    let mut i = from;
    while i < b.len() {
        if b[i] == 10 || b[i] == 13 {
            lines.push(start);
            lines.push(i);
            if b[i] == 13 && i + 1 < b.len() && b[i + 1] == 10 {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    lines.push(start);
    lines.push(b.len());
    lines
}

// text[lo..hi].trim() === want (ASCII trim, KD-1).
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

// RULES_START on text[lo..hi]: the offset of the 12 hash digits, or None.
// /^<!--\s*lair:rules:start\s+v1\s+hash=([a-f\d]{12})\b.*-->\s*$/ : `.` stops at U+2028 / U+2029 (the only line
// terminators a split line can hold), so the bytes between the hash and the last `-->` must not hold them.
fn match_start(text: &str, lo: usize, hi: usize) -> Option<usize> {
    let b = &text.as_bytes()[..hi];
    if !has_at(b, lo, b"<!--") {
        return None;
    }
    let mut p = lo + 4;
    while p < hi && is_space(b[p]) {
        p += 1;
    }
    if !has_at(b, p, b"lair:rules:start") {
        return None;
    }
    p += 16;
    let mut n = p;
    while n < hi && is_space(b[n]) {
        n += 1;
    }
    if n == p || !has_at(b, n, b"v1") {
        return None;
    }
    p = n + 2;
    n = p;
    while n < hi && is_space(b[n]) {
        n += 1;
    }
    if n == p || !has_at(b, n, b"hash=") {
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
    if z < after + 3 || !has_at(b, z - 3, b"-->") {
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

fn empty_block(code: i64) -> RulesBlock {
    RulesBlock { code, start_line: 0, end_line: 0, marker_hash: String::new(), body: String::new(),
        start_text: String::new(), end_text: String::new() }
}

// lines start..end joined by `\n`, trailing empty lines dropped (the body of findBlock).
fn join_body(text: &str, lines: &[usize], start: usize, end: usize) -> String {
    let mut last = end;
    while last > start && lines[2 * last - 2] == lines[2 * last - 1] {
        last -= 1;
    }
    let mut cap = 0;
    let mut k = start;
    while k < last {
        cap += lines[2 * k + 1] - lines[2 * k] + 1;
        k += 1;
    }
    let mut out = String::with_capacity(cap);
    k = start;
    while k < last {
        if k > start {
            out.push('\n');
        }
        out.push_str(&text[lines[2 * k]..lines[2 * k + 1]]);
        k += 1;
    }
    out
}

/// findBlock: the one block, NONE, or the error code.
pub fn find_block(text: &str) -> RulesBlock {
    let lines = split_lines(text, split_bom(text));
    find_in(text, &lines)
}

fn find_in(text: &str, lines: &[usize]) -> RulesBlock {
    let n = lines.len() / 2;
    let mut found = empty_block(NONE);
    let mut i = 0;
    while i < n {
        let m = match_start(text, lines[2 * i], lines[2 * i + 1]);
        if let Some(h) = m {
            if found.code == FOUND {
                return empty_block(MULTIPLE);
            }
            let mut end = n;
            let mut j = i + 1;
            while j < n {
                if match_start(text, lines[2 * j], lines[2 * j + 1]).is_some() {
                    return empty_block(NESTED);
                }
                if trim_is(text, lines[2 * j], lines[2 * j + 1], RULES_END) {
                    end = j;
                    break;
                }
                j += 1;
            }
            if end == n {
                return empty_block(NO_END);
            }
            found = RulesBlock {
                code: FOUND,
                start_line: i,
                end_line: end,
                marker_hash: String::from(&text[h..h + 12]),
                body: join_body(text, lines, i + 1, end),
                start_text: String::from(&text[lines[2 * i]..lines[2 * i + 1]]),
                end_text: String::from(&text[lines[2 * end]..lines[2 * end + 1]]),
            };
            i = end;
        }
        i += 1;
    }
    found
}

// insertLine: the line after a `---` front matter, or 0.
fn insert_line(text: &str, lines: &[usize]) -> usize {
    if !trim_is(text, lines[0], lines[1], "---") {
        return 0;
    }
    let n = lines.len() / 2;
    let mut i = 1;
    while i < n {
        if trim_is(text, lines[2 * i], lines[2 * i + 1], "---") {
            return i + 1;
        }
        i += 1;
    }
    0
}

// Lines a..b of text joined by nl, with nl before the first when `sep`.
fn push_lines(out: &mut String, text: &str, lines: &[usize], a: usize, b: usize, nl: &str, sep: bool) {
    let mut k = a;
    while k < b {
        if sep || k > a {
            out.push_str(nl);
        }
        out.push_str(&text[lines[2 * k]..lines[2 * k + 1]]);
        k += 1;
    }
}

// [startMarker(hash), ...clean.split('\n'), RULES_END] joined by nl.
fn push_rendered(out: &mut String, hash: &str, clean: &str, nl: &str) {
    push_start_marker(out, hash);
    out.push_str(nl);
    let b = clean.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] == 10 {
            out.push_str(&clean[start..i]);
            out.push_str(nl);
            start = i + 1;
        }
        i += 1;
    }
    if b.len() > 0 {
        out.push_str(&clean[start..]);
        out.push_str(nl);
    }
    out.push_str(RULES_END);
}

/// applyBlock: the text with the block put in or replaced; the text itself when the block is already the same.
pub fn apply_block(text: &str, body: &str) -> Result<String, i64> {
    let bom = split_bom(text);
    let nl = if text.len() > bom && newline_of(&text[bom..]) { "\r\n" } else { "\n" };
    let clean = normalize_body(body);
    let hash = rulesha::hash12(&clean);
    let lines = split_lines(text, bom);
    let found = find_in(text, &lines);
    if found.code > NONE {
        return Err(found.code);
    }
    let mut out = String::with_capacity(text.len() + 2 * clean.len() + 160);
    out.push_str(&text[..bom]);
    let n = lines.len() / 2;
    if found.code == FOUND {
        // block.body is already normalized, so blockHash(block.body) is hash12(block.body).
        if found.marker_hash == hash && rulesha::hash12(&found.body) == hash {
            out.push_str(&text[bom..]);
            return Ok(out);
        }
        push_lines(&mut out, text, &lines, 0, found.start_line, nl, false);
        if found.start_line > 0 {
            out.push_str(nl);
        }
        push_rendered(&mut out, &hash, &clean, nl);
        push_lines(&mut out, text, &lines, found.end_line + 1, n, nl, true);
        return Ok(out);
    }
    if text.len() == bom {
        push_rendered(&mut out, &hash, &clean, nl);
        out.push_str(nl);
        return Ok(out);
    }
    let at = insert_line(text, &lines);
    push_lines(&mut out, text, &lines, 0, at, nl, false);
    if at > 0 {
        out.push_str(nl);
    }
    push_rendered(&mut out, &hash, &clean, nl);
    out.push_str(nl);
    push_lines(&mut out, text, &lines, at, n, nl, true);
    Ok(out)
}

/// removeBlock: the text without the block and one empty line right after it; the text itself when there is none.
pub fn remove_block(text: &str) -> Result<String, i64> {
    let bom = split_bom(text);
    let lines = split_lines(text, bom);
    let found = find_in(text, &lines);
    if found.code > NONE {
        return Err(found.code);
    }
    if found.code == NONE {
        return Ok(String::from(text));
    }
    let nl = if newline_of(&text[bom..]) { "\r\n" } else { "\n" };
    let n = lines.len() / 2;
    let mut after = found.end_line + 1;
    if after + 1 < n && lines[2 * after] == lines[2 * after + 1] {
        after += 1;
    }
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..bom]);
    push_lines(&mut out, text, &lines, 0, found.start_line, nl, false);
    push_lines(&mut out, text, &lines, after, n, nl, found.start_line > 0);
    Ok(out)
}

// a.trim() === b.trim() (ASCII trim, KD-1).
fn trim_eq(a: &str, b: &str) -> bool {
    let x = a.as_bytes();
    let y = b.as_bytes();
    let (mut xa, mut xz, mut ya, mut yz) = (0, x.len(), 0, y.len());
    while xa < xz && is_space(x[xa]) {
        xa += 1;
    }
    while xz > xa && is_space(x[xz - 1]) {
        xz -= 1;
    }
    while ya < yz && is_space(y[ya]) {
        ya += 1;
    }
    while yz > ya && is_space(y[yz - 1]) {
        yz -= 1;
    }
    &x[xa..xz] == &y[ya..yz]
}

/// blockEdited: did the edit change the block (marker line or body)?
pub fn block_edited(before: &str, after: &str) -> bool {
    let a = find_block(before);
    let b = find_block(after);
    if a.code > NONE {
        return false;
    }
    if a.code == NONE {
        return b.code != NONE;
    }
    if b.code != FOUND {
        return true;
    }
    // Both bodies are already normalized (findBlock drops CR and trailing LFs), so normalizeBody is the identity.
    !trim_eq(&a.start_text, &b.start_text) || a.body != b.body
}
