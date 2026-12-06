fn unsafe_at(s: &[u8], i: usize) -> usize {
    let n = s.len();
    let c = s[i];
    if (c < 32 && c != 9 && c != 10 && c != 13) || c == 127 {
        return 1;
    }
    if i + 1 < n && ((c == 0xC2 && (0x80..=0x9F).contains(&s[i + 1])) || (c == 0xD8 && s[i + 1] == 0x9C)) {
        return 2;
    }
    if i + 2 < n && c == 0xE2 {
        let (d, e) = (s[i + 1], s[i + 2]);
        if (d == 0x80 && (e == 0x8E || e == 0x8F || (0xAA..=0xAE).contains(&e))) || (d == 0x81 && (0xA6..=0xA9).contains(&e)) {
            return 3;
        }
    }
    0
}

pub fn strip_unsafe_text(text: &str) -> String {
    let s = text.as_bytes();
    let n = s.len();
    let mut out = String::with_capacity(n);
    let mut run = 0;
    let mut i = 0;
    while i < n {
        let w = unsafe_at(s, i);
        if w > 0 {
            out.push_str(&text[run..i]);
            i += w;
            run = i;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[run..n]);
    out
}

fn find(text: &[u8], start: usize, end: usize, byte: u8) -> usize {
    let mut at: usize = start;
    while at < end {
        if text[at] == byte { return at; }
        at = at + 1;
    }
    return at;
}

fn space(byte: u8) -> bool {
    return byte == 32 || (9 <= byte && byte <= 13);
}

fn trim(text: &[u8], start: usize, end: usize) -> (usize, usize) {
    let mut lo: usize = start;
    let mut hi: usize = end;
    while lo < hi && space(text[lo]) { lo = lo + 1; }
    while lo < hi && space(text[hi - 1]) { hi = hi - 1; }
    return (lo, hi);
}

fn equal(a: &[u8], lo: usize, hi: usize, b: &[u8], other: usize, stop: usize) -> bool {
    if hi - lo != stop - other { return false; }
    let mut i: usize = 0;
    while i < hi - lo {
        if a[lo + i] != b[other + i] { return false; }
        i = i + 1;
    }
    return true;
}

fn literal(text: &[u8], lo: usize, hi: usize, word: &[u8]) -> bool {
    return equal(text, lo, hi, word, 0, word.len());
}

fn advance(end: usize, limit: usize) -> usize {
    if end < limit { return end + 1; }
    return end;
}

fn digit(c: u8) -> bool {
    return 48 <= c && c <= 57;
}

fn sid_ok(text: &[u8], lo: usize, hi: usize) -> bool {
    if hi - lo < 7 || !literal(text, lo, lo + 4, b"S-1-") { return false; }
    let mut at: usize = lo + 4;
    let mut separated: bool = false;
    let mut has_digit: bool = false;
    while at < hi {
        let c: u8 = text[at];
        if digit(c) {
            has_digit = true;
        } else if c == 45 && has_digit {
            separated = true;
            has_digit = false;
        } else {
            return false;
        }
        at = at + 1;
    }
    return separated && has_digit;
}

fn rights32(text: &[u8], lo: usize, hi: usize) -> i64 {
    let (start, _unused_end): (usize, usize) = trim(text, lo, hi);
    let mut at: usize = start;
    if at == hi { return -1; }
    let negative: bool = text[at] == 45;
    if negative || text[at] == 43 { at = at + 1; }
    if at == hi || !digit(text[at]) { return -1; }
    let mut value: i64 = 0;
    while at < hi && digit(text[at]) {
        value = value * 10 + i64::from(text[at] - 48);
        if value > 9007199254740991 { return -1; }
        at = at + 1;
    }
    if negative { value = -value; }
    return value & 4294967295;
}

pub fn judge_acl(output: &str, mask: i64) -> i64 {
    let text = output.as_bytes();
    let n: usize = text.len();
    let mut user_lo: usize = 0;
    let mut user_hi: usize = 0;
    let mut owner_lo: usize = 0;
    let mut owner_hi: usize = 0;
    let mut ended: bool = false;
    let mut reparse: bool = false;
    let mut unsafe_acl: bool = false;
    let mut unknown: bool = false;
    let mut entries: bool = false;
    let mut at: usize = 0;
    while at < n {
        let end: usize = find(text, at, n, 10);
        let (lo, hi): (usize, usize) = trim(text, at, end);
        let tag_end: usize = find(text, lo, hi, 32);
        let sid: usize = advance(tag_end, hi);
        let sid_end: usize = find(text, sid, hi, 32);
        at = advance(end, n);
        if literal(text, lo, tag_end, b"REPARSE") {
            reparse = true;
        } else if literal(text, lo, tag_end, b"USER") {
            user_lo = sid;
            user_hi = sid;
            if sid_ok(text, sid, sid_end) { user_hi = sid_end; }
        } else if literal(text, lo, tag_end, b"OWNER") {
            owner_lo = sid;
            owner_hi = sid_end;
        } else if literal(text, lo, tag_end, b"END") {
            ended = true;
        } else if literal(text, lo, tag_end, b"ACE") {
            entries = true;
            let kind: usize = advance(sid_end, hi);
            let kind_end: usize = find(text, kind, hi, 32);
            if !literal(text, kind, kind_end, b"Allow") { continue; }
            let rights: usize = advance(kind_end, hi);
            let rights_end: usize = find(text, rights, hi, 32);
            let inherit: usize = advance(rights_end, hi);
            let inherit_end: usize = find(text, inherit, hi, 32);
            let value: i64 = rights32(text, rights, rights_end);
            if !sid_ok(text, sid, sid_end) || value < 0 {
                unknown = true;
                continue;
            }
            if (value & (mask & 4294967295)) == 0 { continue; }
            if equal(text, sid, sid_end, text, user_lo, user_hi)
                || literal(text, sid, sid_end, b"S-1-5-18")
                || literal(text, sid, sid_end, b"S-1-5-32-544")
                || (literal(text, sid, sid_end, b"S-1-3-0") && literal(text, inherit, inherit_end, b"1"))
            { continue; }
            unsafe_acl = true;
        }
    }
    if reparse { return 3; }
    if user_lo == user_hi || !ended || !entries { return 2; }
    if !sid_ok(text, owner_lo, owner_hi) {
        unknown = true;
    } else if !equal(text, owner_lo, owner_hi, text, user_lo, user_hi)
        && !literal(text, owner_lo, owner_hi, b"S-1-5-32-544")
    {
        unsafe_acl = true;
    }
    if unsafe_acl { return 1; }
    if unknown { return 2; }
    return 0;
}

// Kind: 0 nullish, 1 string, 2 other.
pub fn optional_text(kind: i64, units: i64, max: i64) -> i64 {
    if kind == 0 { return 0; }
    if kind != 1 || units > max { return 2; }
    if units == 0 { return 0; }
    return 1;
}

pub fn session_id_plain_ok(input: &str) -> bool {
    let text = input.as_bytes();
    let n: usize = text.len();
    if n == 0 || n > 128 { return false; }
    let mut at: usize = 0;
    while at < n {
        let c: u8 = text[at];
        if !(digit(c) || (65 <= c && c <= 90) || (97 <= c && c <= 122)
            || c == 46 || c == 95 || c == 45)
        { return false; }
        at = at + 1;
    }
    return true;
}

pub fn session_id_ok(is_text: bool, text: &str, open_session: bool) -> bool {
    if !is_text { return false; }
    if text.len() >= 7 && literal(text.as_bytes(), 0, 7, b"lair://") { return open_session; }
    return session_id_plain_ok(text);
}

pub fn line_id_ok(is_text: bool, id: &str) -> bool {
    return is_text && id.len() != 0;
}

pub fn line_clean(text: &str) -> String {
    let mut clean: String = strip_unsafe_text(text);
    let bytes = clean.as_bytes();
    let n: usize = bytes.len();
    let mut at: usize = 0;
    let mut units: i64 = 0;
    while at < n {
        let c: u8 = bytes[at];
        if c < 128 || 192 <= c {
            let mut width_units: i64 = 1;
            if c >= 240 { width_units = 2; }
            if units + width_units > 500 {
                clean.truncate(at);
                return clean;
            }
            units = units + width_units;
        }
        at = at + 1;
    }
    return clean;
}

pub fn socket_choice(inside_len: i64, outside_len: i64, limit: i64) -> i64 {
    if inside_len <= limit { return 0; }
    if outside_len <= limit { return 1; }
    return 2;
}
