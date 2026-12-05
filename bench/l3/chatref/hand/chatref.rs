fn tail_width() -> usize { 44 }
fn uuid_width() -> usize { 36 }

fn escape_byte(b: u8) -> bool {
    b == 92 || b == 91 || b == 93
}

fn title_end(text: &str, at: usize) -> i64 {
    let bytes = text.as_bytes();
    let n = bytes.len();
    if at >= n || n - at < 2 || bytes[at] != 64 || bytes[at + 1] != 91 {
        return -1;
    }
    let mut i = at + 2;
    while i < n {
        let b = bytes[i];
        if b == 93 { return i as i64; }
        if b == 91 || b == 10 { return -1; }
        if b == 92 {
            if i + 1 >= n || !escape_byte(bytes[i + 1]) { return -1; }
            i += 1;
        }
        i += 1;
    }
    -1
}

pub fn ref_at(text: &str, at: usize) -> i64 {
    let close = title_end(text, at);
    if close < 0 { return -1; }
    let close = close as usize;
    let bytes = text.as_bytes();
    if bytes.len() - close < tail_width()
        || bytes[close + 1] != 40 || bytes[close + 2] != 99
        || bytes[close + 3] != 104 || bytes[close + 4] != 97
        || bytes[close + 5] != 116 || bytes[close + 6] != 58
        || bytes[close + 43] != 41
    {
        return -1;
    }
    let mut j = 0;
    while j < uuid_width() {
        let b = bytes[close + 7 + j];
        if j == 8 || j == 13 || j == 18 || j == 23 {
            if b != 45 { return -1; }
        } else if !(48 <= b && b <= 57 || 97 <= b && b <= 102) {
            return -1;
        }
        j += 1;
    }
    (close + tail_width()) as i64
}

pub fn ref_open(text: &str, from: usize) -> i64 {
    let bytes = text.as_bytes();
    let mut i = from;
    while i < bytes.len() {
        if bytes[i] == 64 && i + 1 < bytes.len() && bytes[i + 1] == 91 {
            return i as i64;
        }
        i += 1;
    }
    -1
}

pub fn has_open(text: &str) -> bool {
    ref_open(text, 0) >= 0
}

pub fn ref_candidates(text: &str) -> Vec<i64> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let end = ref_at(text, i);
        if end < 0 {
            i += 1;
        } else {
            let mut left = i;
            while left > 0 && bytes[left - 1] == 92 {
                left -= 1;
            }
            if (i - left) % 2 == 0 {
                out.push(i as i64);
                out.push(end - tail_width() as i64);
                out.push(end);
            }
            i = end as usize;
        }
    }
    out
}

// Inputs are candidate triples from ref_candidates and one flag per triple.
pub fn split_pieces(text: &str, cands: &[i64], accept: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut cursor = 0;
    let mut i = 0;
    while i < accept.len() && i < cands.len() / 3 {
        if accept[i] != 0 {
            let at = cands[3 * i];
            let end = cands[3 * i + 2];
            if at > cursor {
                out.push(0);
                out.push(cursor);
                out.push(at);
            }
            out.push(1);
            out.push(at);
            out.push(end);
            cursor = end;
        }
        i += 1;
    }
    if cursor < text.len() as i64 {
        out.push(0);
        out.push(cursor);
        out.push(text.len() as i64);
    }
    out
}

pub fn unescape_title(text: &str) -> String {
    unescape_into(String::new(), text)
}

fn unescape_into(mut out: String, text: &str) -> String {
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 92 && i + 1 < bytes.len() && escape_byte(bytes[i + 1]) {
            out.push_str(&text[start..i]);
            start = i + 1;
            i += 1;
        }
        i += 1;
    }
    out.push_str(&text[start..]);
    out
}

// JS whitespace table from bench/l3/crsession/root.pruv, space_at.
fn space_at(text: &str, i: usize) -> usize {
    let s = text.as_bytes();
    let n = s.len();
    let c = s[i];
    if (9 <= c && c <= 13) || c == 32 {
        return 1;
    }
    if c == 194 && i + 1 < n && s[i + 1] == 160 {
        return 2;
    }
    if i + 2 < n {
        let d = s[i + 1];
        let e = s[i + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && (e <= 138 || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

pub fn chat_ref_text(title: &str, id: &str) -> String {
    let bytes = title.as_bytes();
    let mut out = String::new();
    out.push_str("@[");
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let width = space_at(title, i);
        if width > 0 {
            let lo = i;
            let mut newline = bytes[i] == 13 || bytes[i] == 10;
            i += width;
            while i < bytes.len() {
                let step = space_at(title, i);
                if step == 0 { break; }
                newline = newline || bytes[i] == 13 || bytes[i] == 10;
                i += step;
            }
            if newline {
                out.push_str(&title[start..lo]);
                out.push(' ');
                start = i;
            }
        } else {
            if escape_byte(bytes[i]) {
                out.push_str(&title[start..i]);
                out.push('\\');
                start = i;
            }
            i += 1;
        }
    }
    out.push_str(&title[start..]);
    out.push_str("](chat:");
    out.push_str(id);
    out.push_str(")");
    out
}

fn mcp_at(text: &str, close: i64) -> i64 {
    if close < 0 { return -1; }
    let close = close as usize;
    let bytes = text.as_bytes();
    if bytes.len() - close < 15
        || bytes[close + 1] != 40 || bytes[close + 2] != 109
        || bytes[close + 3] != 99 || bytes[close + 4] != 112
        || bytes[close + 5] != 58
    {
        return -1;
    }
    let mut i = close + 6;
    while i < bytes.len() && i - (close + 6) <= 64 {
        let b = bytes[i];
        if b == 41 && i - (close + 6) >= 8 {
            return (i + 1) as i64;
        }
        if !(65 <= b && b <= 90 || 97 <= b && b <= 122 || 48 <= b && b <= 57 || b == 45) {
            return -1;
        }
        i += 1;
    }
    -1
}

fn replace_mcp(text: &str) -> String {
    let mut out = String::new();
    let mut start = 0;
    let mut i = 0;
    while i < text.len() {
        let close = title_end(text, i);
        let end = mcp_at(text, close);
        if end < 0 {
            i += 1;
        } else {
            out.push_str(&text[start..i]);
            out.push('@');
            out = unescape_into(out, &text[i + 2..close as usize]);
            i = end as usize;
            start = i;
        }
    }
    out.push_str(&text[start..]);
    out
}

pub fn chat_ref_plain(text: &str, accept: &[i64]) -> String {
    let cands = ref_candidates(text);
    let pieces = split_pieces(text, &cands, accept);
    let mut joined = String::new();
    let mut i = 0;
    while i < pieces.len() {
        let start = pieces[i + 1] as usize;
        let end = pieces[i + 2] as usize;
        if pieces[i] == 0 {
            joined.push_str(&text[start..end]);
        } else {
            joined.push('@');
            joined = unescape_into(joined, &text[start + 2..end - tail_width()]);
        }
        i += 3;
    }
    replace_mcp(&joined)
}
