// LMAP-BW hand Rust (written first): the text side of the shared-chat web page, src/web/share.ts at Lair e148099a.
// `markdown_blocks` = renderMarkdown's block split (l90), `inline_spans` = appendInline's spans (l77),
// `base64url_*` / `base64_*` = base64urlToBytes (l30) / base64ToBytes (l38) with atob's forgiving-base64 decode.
// Texts are UTF-8 and scanned by byte: every delimiter is ASCII, so byte slices cut where the TS cuts UTF-16 units.
// White space is ASCII 9..13 and 32 (KD-1). root.pruv has the same fns in the same order.

const MAX_TEXT: usize = 1 << 30;

// `\s` / `trim()` (KD-1: ASCII 9..13 and 32)
fn is_ws(b: u8) -> bool {
    b == 32 || (9..=13).contains(&b)
}

// `[\w+#.-]` (`\w` is ASCII without the u flag)
fn is_lang(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'+' || b == b'#' || b == b'.' || b == b'-'
}

// out += t[a..b] (cuts are next to ASCII bytes or at line ends; a cut inside a char or past the cap adds nothing)
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) && out.len() + (b - a) <= MAX_TEXT {
        out.push_str(&t[a..b]);
    }
    out
}

// out += the ASCII byte c
fn push_byte(mut out: String, c: u8) -> String {
    if out.len() < MAX_TEXT {
        out.push(c as char);
    }
    out
}

// first i >= a with t[i] not white space, up to e
fn skip_ws(t: &[u8], a: usize, e: usize) -> usize {
    let mut i = a;
    while i < e && is_ws(t[i]) {
        i += 1;
    }
    i
}

// `(.*)$` on t[a..e): `.` stops at U+2028 / U+2029 (E2 80 A8 / A9); lines hold no \n or \r
fn dot_all(t: &[u8], a: usize, e: usize) -> bool {
    let mut i = a;
    while i + 2 < e {
        if t[i] == 0xE2 && t[i + 1] == 0x80 && (t[i + 2] == 0xA8 || t[i + 2] == 0xA9) {
            return false;
        }
        i += 1;
    }
    true
}

// the end of the line starting at a: the first \n or \r at or after a, or the text end
fn line_end(t: &[u8], a: usize) -> usize {
    let mut i = a;
    while i < t.len() && t[i] != b'\n' && t[i] != b'\r' {
        i += 1;
    }
    i
}

// the start of the next line after the end e (`\r\n?` and `\n` end a line); len + 1 when e is the text end
fn line_next(t: &[u8], e: usize) -> usize {
    if e >= t.len() {
        return t.len() + 1;
    }
    if t[e] == b'\r' && e + 1 < t.len() && t[e + 1] == b'\n' {
        return e + 2;
    }
    e + 1
}

// `^\s*```\s*([\w+#.-]*)\s*$`: the end of the language, or -1 (the language starts at the first non-space after ```)
fn fence_open(t: &[u8], a: usize, e: usize) -> i64 {
    let i = skip_ws(t, a, e);
    if i + 3 > e || t[i] != b'`' || t[i + 1] != b'`' || t[i + 2] != b'`' {
        return -1;
    }
    let j = skip_ws(t, i + 3, e);
    let mut k = j;
    while k < e && is_lang(t[k]) {
        k += 1;
    }
    if skip_ws(t, k, e) != e {
        return -1;
    }
    k as i64
}

// `^\s*```\s*$`
fn fence_close(t: &[u8], a: usize, e: usize) -> bool {
    let i = skip_ws(t, a, e);
    i + 3 <= e && t[i] == b'`' && t[i + 1] == b'`' && t[i + 2] == b'`' && skip_ws(t, i + 3, e) == e
}

// `^\s*\|`
fn table_row(t: &[u8], a: usize, e: usize) -> bool {
    let i = skip_ws(t, a, e);
    i < e && t[i] == b'|'
}

// `^(#{1,6})\s+(.*)$`: the number of `#` (the text starts after the white space), or 0
fn heading_marks(t: &[u8], a: usize, e: usize) -> usize {
    let mut h = a;
    while h < e && t[h] == b'#' {
        h += 1;
    }
    if h == a || h - a > 6 || h == e || !is_ws(t[h]) {
        return 0;
    }
    if !dot_all(t, skip_ws(t, h, e), e) {
        return 0;
    }
    h - a
}

// `^\s*(?:([-*])|(\d+\.))\s+(.*)$`: 1 bullet, 2 ordered, 0 none; the text starts after the white space
fn item_kind(t: &[u8], a: usize, e: usize) -> i64 {
    let i = skip_ws(t, a, e);
    let mut kind = 1;
    let mut j = i + 1;
    if i >= e {
        return 0;
    }
    if t[i] != b'-' && t[i] != b'*' {
        let mut d = i;
        while d < e && t[d].is_ascii_digit() {
            d += 1;
        }
        if d == i || d >= e || t[d] != b'.' {
            return 0;
        }
        kind = 2;
        j = d + 1;
    }
    if j >= e || !is_ws(t[j]) {
        return 0;
    }
    if !dot_all(t, skip_ws(t, j, e), e) {
        return 0;
    }
    kind
}

// the item text start: after the marker and its white space (item_kind(t, a, e) > 0)
fn item_text(t: &[u8], a: usize, e: usize) -> usize {
    let mut j = skip_ws(t, a, e);
    while j < e && t[j].is_ascii_digit() {
        j += 1;
    }
    if j >= e {
        return e;
    }
    skip_ws(t, j + 1, e)
}

/// renderMarkdown's blocks, one token each: `P<text>` paragraph (lines joined by \n), `H<2|3|4><text>` heading,
/// `C<lang>\n<body>` fence, `T<rows>` table run, `U` / `O` + `\n<item>` per item a bullet / ordered list.
/// The host runs `inline_spans` on P / H texts and on each list item.
pub fn markdown_blocks(source: &str) -> Vec<String> {
    let t = source.as_bytes();
    let n = t.len();
    let mut out: Vec<String> = Vec::new();
    if n > MAX_TEXT {
        return out;
    }
    let mut para = String::new(); // "P" + lines once a line is held
    let mut list = String::new(); // "U" / "O" + items while a list is open
    let mut ordered = false;
    let mut a = 0;
    while a <= n {
        let e = line_end(t, a);
        let mut next = line_next(t, e);
        let lang = fence_open(t, a, e);
        let blank = skip_ws(t, a, e) == e;
        let row = !blank && table_row(t, a, e);
        let mut marks = 0;
        if lang < 0 && !blank && !row {
            marks = heading_marks(t, a, e);
        }
        let mut kind = 0;
        if lang < 0 && !blank && !row && marks == 0 {
            kind = item_kind(t, a, e);
        }
        // flush(), and `list = null` unless an item of the open list's kind follows
        if !para.is_empty() && (lang >= 0 || blank || row || marks > 0 || kind > 0) {
            out.push(para);
            para = String::new();
        }
        if !list.is_empty() && (kind == 0 || (kind == 2) != ordered) {
            out.push(list);
            list = String::new();
        }
        if lang >= 0 {
            let mut code = String::with_capacity(lang as usize - a);
            code = push_byte(code, b'C');
            let mut ls = skip_ws(t, a, e) + 3; // after the ``` (fence_open matched it, so ls <= lang)
            if ls > lang as usize {
                ls = lang as usize;
            }
            code = push_span(code, source, skip_ws(t, ls, e), lang as usize);
            code = push_byte(code, b'\n');
            let mut first = true;
            while next <= n {
                let be = line_end(t, next);
                if fence_close(t, next, be) {
                    break;
                }
                if !first {
                    code = push_byte(code, b'\n');
                }
                code = push_span(code, source, next, be);
                first = false;
                next = line_next(t, be);
            }
            out.push(code);
            if next <= n {
                next = line_next(t, line_end(t, next));
            }
        } else if blank {
        } else if row {
            let mut rows = String::with_capacity(e - a + 1);
            rows = push_byte(rows, b'T');
            rows = push_span(rows, source, a, e);
            while next <= n {
                let re = line_end(t, next);
                if !table_row(t, next, re) {
                    break;
                }
                rows = push_byte(rows, b'\n');
                rows = push_span(rows, source, next, re);
                next = line_next(t, re);
            }
            out.push(rows);
        } else if marks > 0 {
            let mut head = String::with_capacity(e - a + 2);
            head = push_byte(head, b'H');
            if marks >= 3 {
                head = push_byte(head, b'4');
            } else {
                head = push_byte(head, b'1' + marks as u8);
            }
            head = push_span(head, source, skip_ws(t, a + marks, e), e);
            out.push(head);
        } else if kind > 0 {
            if list.is_empty() {
                ordered = kind == 2;
                if ordered {
                    list = push_byte(list, b'O');
                } else {
                    list = push_byte(list, b'U');
                }
            }
            list = push_byte(list, b'\n');
            list = push_span(list, source, item_text(t, a, e), e);
        } else {
            if para.is_empty() {
                para = push_byte(para, b'P');
            } else {
                para = push_byte(para, b'\n');
            }
            para = push_span(para, source, a, e);
        }
        a = next;
    }
    if !para.is_empty() {
        out.push(para);
    }
    if !list.is_empty() {
        out.push(list);
    }
    out
}

// `[label](url)` flattened to `label (url)` (`\[([^\]]*)\]\(([^)\s]*)\)`, global, left to right)
fn flatten_links(source: &str) -> String {
    let t = source.as_bytes();
    let n = t.len();
    let mut flat = String::with_capacity(n);
    let mut last = 0;
    let mut close = 0; // the first `]` at or after i (n when none); recomputed once i passes it
    let mut i = 0;
    while i < n {
        if t[i] == b'[' {
            if close <= i {
                close = i + 1;
                while close < n && t[close] != b']' {
                    close += 1;
                }
            }
            if close + 1 < n && t[close + 1] == b'(' {
                let mut k = close + 2;
                while k < n && t[k] != b')' && !is_ws(t[k]) {
                    k += 1;
                }
                if k < n && t[k] == b')' {
                    flat = push_span(flat, source, last, i);
                    flat = push_span(flat, source, i + 1, close);
                    flat = push_byte(flat, b' ');
                    flat = push_byte(flat, b'(');
                    flat = push_span(flat, source, close + 2, k);
                    flat = push_byte(flat, b')');
                    i = k + 1;
                    last = i;
                    continue;
                }
            }
        }
        i += 1;
    }
    flat = push_span(flat, source, last, n);
    flat
}

// a token: the kind letter, then t[a..b)
fn token(kind: u8, t: &str, a: usize, b: usize) -> String {
    let mut s = String::with_capacity(b - a + 1);
    s.push(kind as char);
    s = push_span(s, t, a, b);
    s
}

/// appendInline's spans over the flattened text, one token each: `t<text>` text between, `c<code>` for
/// `` `([^`]+)` ``, `s<strong>` for `\*\*([^*]+)\*\*`.
pub fn inline_spans(source: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if source.len() > MAX_TEXT {
        return out;
    }
    let flat = flatten_links(source);
    let f = flat.as_bytes();
    let m = f.len();
    let mut last = 0;
    let mut i = 0;
    while i < m {
        if f[i] == b'`' {
            let mut j = i + 1;
            while j < m && f[j] != b'`' {
                j += 1;
            }
            if j < m && j > i + 1 {
                if i > last {
                    out.push(token(b't', &flat, last, i));
                }
                out.push(token(b'c', &flat, i + 1, j));
                i = j + 1;
                last = i;
                continue;
            }
        } else if f[i] == b'*' && i + 1 < m && f[i + 1] == b'*' {
            let mut j = i + 2;
            while j < m && f[j] != b'*' {
                j += 1;
            }
            if j + 1 < m && j > i + 2 && f[j + 1] == b'*' {
                if i > last {
                    out.push(token(b't', &flat, last, i));
                }
                out.push(token(b's', &flat, i + 2, j));
                i = j + 2;
                last = i;
                continue;
            }
        }
        i += 1;
    }
    if last < m {
        out.push(token(b't', &flat, last, m));
    }
    out
}

// forgiving-base64 white space (ASCII 9, 10, 12, 13, 32)
fn is_b64_ws(b: u8) -> bool {
    b == 32 || b == 9 || b == 10 || b == 12 || b == 13
}

// the 6-bit value of an alphabet char, -1 otherwise; `url` maps `-` / `_` too (the TS replace before atob)
fn b64_value(b: u8, url: bool) -> i64 {
    if b.is_ascii_uppercase() {
        return (b - b'A') as i64;
    }
    if b.is_ascii_lowercase() {
        return (b - b'a') as i64 + 26;
    }
    if b.is_ascii_digit() {
        return (b - b'0') as i64 + 52;
    }
    if b == b'+' || (url && b == b'-') {
        return 62;
    }
    if b == b'/' || (url && b == b'_') {
        return 63;
    }
    -1
}

// atob(value + '=' padding to %4 when url): the count of data chars to decode, or -1 (InvalidCharacterError)
fn data_len(value: &str, url: bool) -> i64 {
    let t = value.as_bytes();
    let mut count: i64 = 0; // non white space chars
    let mut first_bad: i64 = -1; // the data index of the first char outside the alphabet (`=` included)
    let mut last1 = 0u8;
    let mut last2 = 0u8;
    let mut i = 0;
    while i < t.len() {
        let b = t[i];
        i += 1;
        if is_b64_ws(b) {
            continue;
        }
        if b >= 128 {
            return -1;
        }
        if first_bad < 0 && b64_value(b, url) < 0 {
            first_bad = count;
        }
        last2 = last1;
        last1 = b;
        count += 1;
    }
    let mut pad = 0;
    if url {
        pad = (4 - t.len() as i64 % 4) % 4;
    }
    if pad >= 2 {
        last2 = b'=';
        last1 = b'=';
    } else if pad == 1 {
        last2 = last1;
        last1 = b'=';
    }
    let d = count + pad;
    let mut strip = 0;
    if d % 4 == 0 && d >= 1 && last1 == b'=' {
        if d >= 2 && last2 == b'=' {
            strip = 2;
        } else {
            strip = 1;
        }
    }
    let e = d - strip;
    if e % 4 == 1 || e > count || (first_bad >= 0 && first_bad < e) {
        return -1;
    }
    e
}

// the bytes of the first e data chars (data_len(value, url) == e), 4 chars to 3 bytes
fn decode(value: &str, url: bool, e: i64) -> Vec<u8> {
    let mut size = e / 4 * 3;
    if e % 4 != 0 {
        size += e % 4 - 1;
    }
    let mut out: Vec<u8> = Vec::with_capacity(size as usize);
    let (mut v0, mut v1, mut v2) = (0i64, 0i64, 0i64);
    let mut p: i64 = 0;
    let t = value.as_bytes();
    let mut i = 0;
    while i < t.len() && p < e {
        let b = t[i];
        i += 1;
        if is_b64_ws(b) {
            continue;
        }
        let mut v = b64_value(b, url);
        if v < 0 {
            v = 0;
        }
        let q = p % 4;
        if q == 0 {
            v0 = v;
        } else if q == 1 {
            v1 = v;
        } else if q == 2 {
            v2 = v;
        } else {
            out.push((v0 * 4 + v1 / 16) as u8);
            out.push((v1 % 16 * 16 + v2 / 4) as u8);
            out.push((v2 % 4 * 64 + v) as u8);
        }
        p += 1;
    }
    if p % 4 >= 2 {
        out.push((v0 * 4 + v1 / 16) as u8);
    }
    if p % 4 == 3 {
        out.push((v1 % 16 * 16 + v2 / 4) as u8);
    }
    out
}

/// base64urlToBytes(value) does not throw
pub fn base64url_ok(value: &str) -> bool {
    data_len(value, true) >= 0
}

/// base64urlToBytes(value), empty when it throws (`base64url_ok` false; LG-11 shape)
pub fn base64url_to_bytes(value: &str) -> Vec<u8> {
    let e = data_len(value, true);
    if e < 0 {
        return Vec::new();
    }
    decode(value, true, e)
}

/// base64ToBytes(value) does not throw
pub fn base64_ok(value: &str) -> bool {
    data_len(value, false) >= 0
}

/// base64ToBytes(value), empty when it throws (`base64_ok` false; LG-11 shape)
pub fn base64_to_bytes(value: &str) -> Vec<u8> {
    let e = data_len(value, false);
    if e < 0 {
        return Vec::new();
    }
    decode(value, false, e)
}
