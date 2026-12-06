// Hand Rust for the pure parts of Lair src/backend/mcp-client.ts (5f14b25b): SSE line reader, WWW-Authenticate
// parameters, one-line text, failure kinds and tool-info decisions. Bytes are walked as u8 with usize positions.

// ---------------------------------------------------------------- whitespace (copied from bench/l3/actmarks)
// Width of the JavaScript `\s` character at byte i (0 when it is not one): ASCII, U+00A0, U+1680, U+2000..U+200A,
// U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF.
fn space_at(s: &str, i: usize) -> usize {
    let n = s.len();
    let bytes = s.as_bytes();
    let c = bytes[i];
    if (9 <= c && c <= 13) || c == 32 { return 1; }
    if c == 194 && n - i >= 2 && bytes[i + 1] == 160 { return 2; }
    if n - i >= 3 {
        let d = bytes[i + 1];
        let e = bytes[i + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128 <= e && e <= 138) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

fn space_before(s: &str, end: usize) -> usize {
    if end >= 1 && space_at(s, end - 1) == 1 { return 1; }
    if end >= 2 && space_at(s, end - 2) == 2 { return 2; }
    if end >= 3 && space_at(s, end - 3) == 3 { return 3; }
    0
}

// End of the character starting at boundary i.
fn next(s: &str, i: usize) -> usize {
    let mut j = i + 1;
    while j < s.len() && !s.is_char_boundary(j) {
        j = j + 1;
    }
    j
}

// ---------------------------------------------------------------- oneLine, lastLine
// KD-1: the cut is made at `max` UTF-16 units counted from the UTF-8 bytes; a character that would straddle the cut
// (the high half of a surrogate pair is the last kept unit in JavaScript) is dropped whole.
fn push_one_line(out: &mut String, text: &str, max: usize) {
    let n = text.len();
    let mut i = 0;
    let mut run = 0;
    let mut units = 0;
    let mut pending = false;
    let mut cut = false;
    while i < n {
        let w = space_at(text, i);
        if w > 0 {
            if text.is_char_boundary(run) && text.is_char_boundary(i) { out.push_str(&text[run..i]); }
            if units > 0 { pending = true; }
            i = i + w;
            run = i;
            continue;
        }
        let j = next(text, i);
        let u = if j - i == 4 { 2 } else { 1 };
        let need = if pending { u + 1 } else { u };
        if units + need > max {
            cut = true;
            break;
        }
        if pending {
            out.push(' ');
            units = units + 1;
            pending = false;
        }
        units = units + u;
        i = j;
    }
    if text.is_char_boundary(run) && text.is_char_boundary(i) { out.push_str(&text[run..i]); }
    // JavaScript cuts the collapsed line at `max` units: a pending space that fits stays (`slice` keeps it).
    if cut && pending && units < max { out.push(' '); }
}

pub fn one_line(text: &str, max: i64) -> String {
    let m = max as usize;
    let cap = if text.len() < 3 * m { text.len() } else { 3 * m };
    let mut out = String::with_capacity(cap);
    push_one_line(&mut out, text, m);
    out
}

pub fn last_line(text: &str) -> String {
    let mut end = text.len();
    while end > 0 {
        let w = space_before(text, end);
        if w == 0 { break; }
        end = end - w;
    }
    let mut start = end;
    while start > 0 && text.as_bytes()[start - 1] != 10 {
        start = start - 1;
    }
    let mut out = String::with_capacity(end - start);
    if text.is_char_boundary(start) && text.is_char_boundary(end) {
        push_one_line(&mut out, &text[start..end], 200);
    }
    out
}

// ---------------------------------------------------------------- challengeParam
fn name_byte(kind: i64, k: usize) -> u8 {
    if kind == 0 {
        if k == 0 { return b's'; }
        if k == 1 { return b'c'; }
        if k == 2 { return b'o'; }
        if k == 3 { return b'p'; }
        return b'e';
    }
    if k == 0 { return b'e'; }
    if k == 1 { return b'r'; }
    if k == 2 { return b'r'; }
    if k == 3 { return b'o'; }
    b'r'
}

fn name_at(bytes: &[u8], q: usize, kind: i64) -> bool {
    let mut k = 0;
    while k < 5 {
        if (bytes[q + k] | 32) != name_byte(kind, k) { return false; }
        k = k + 1;
    }
    true
}

fn skip_space(s: &str, from: usize) -> usize {
    let mut p = from;
    while p < s.len() {
        let w = space_at(s, p);
        if w == 0 { break; }
        p = p + w;
    }
    p
}

// Value range [start, end) of the first `name = value` after a space, comma or the start; start == end when empty or
// absent (the regex `(?:^|[\s,])name\s*=\s*(?:"([^"]*)"|([^\s,"]+))`, ASCII case-insensitive name).
fn param_range(h: &str, kind: i64) -> (usize, usize) {
    let bytes = h.as_bytes();
    let n = bytes.len();
    let mut q = 0;
    while q + 5 <= n {
        let first = bytes[q] | 32;
        if first == name_byte(kind, 0) && (q == 0 || bytes[q - 1] == 44 || space_before(h, q) > 0) && name_at(bytes, q, kind) {
            let mut p = skip_space(h, q + 5);
            if p < n && bytes[p] == 61 {
                p = skip_space(h, p + 1);
                if p < n && bytes[p] == 34 {
                    let mut e = p + 1;
                    while e < n && bytes[e] != 34 { e = e + 1; }
                    if e < n { return (p + 1, e); }
                } else {
                    let mut e = p;
                    while e < n && bytes[e] != 44 && bytes[e] != 34 && space_at(h, e) == 0 { e = e + 1; }
                    if e > p { return (p, e); }
                }
            }
        }
        q = q + 1;
    }
    (0, 0)
}

pub fn challenge_param(header: &str, kind: i64) -> String {
    let (start, end) = param_range(header, kind);
    let mut out = String::new();
    if start < end && header.is_char_boundary(start) && header.is_char_boundary(end) {
        out = String::with_capacity(end - start);
        push_one_line(&mut out, &header[start..end], 200);
    }
    out
}

// ---------------------------------------------------------------- JSON-RPC decisions
// rpcErrorOf: the code is the server's number, else -32603.
pub fn rpc_error_code(is_number: bool, code: i64) -> i64 {
    if is_number { code } else { -32603 }
}

// rpcErrorOf: a server message that is not text is replaced by the app's own sentence.
pub fn rpc_error_app_text(message_is_string: bool) -> bool {
    !message_is_string
}

// serverRequestReply: 0 = empty result (ping), -32601 = error reply.
pub fn server_reply_code(is_ping: bool) -> i64 {
    if is_ping { 0 } else { -32601 }
}

// id_kind: 0 absent, 1 number, 2 other; method_kind: 0 not text, 1 "ping", 2 other text.
// 0 ignore, 1 reply with an empty result, 2 reply with the error, 3 a response with a number id.
pub fn stdio_kind(id_kind: i64, method_kind: i64) -> i64 {
    if id_kind != 0 && method_kind != 0 {
        if method_kind == 1 { return 1; }
        return 2;
    }
    if id_kind == 1 { return 3; }
    0
}

// pick: 0 ignore, 1 / 2 reply as above, 3 the response for this request.
pub fn pick_kind(id_kind: i64, method_kind: i64, id_matches: bool) -> i64 {
    if id_kind != 0 && method_kind != 0 {
        if method_kind == 1 { return 1; }
        return 2;
    }
    if id_matches { return 3; }
    0
}

// stdio onLine: trim, then the text must start with `{`.
pub fn stdio_line_ok(line: &str) -> bool {
    let n = line.len();
    let mut i = 0;
    while i < n {
        let w = space_at(line, i);
        if w == 0 { break; }
        i = i + w;
    }
    i < n && line.as_bytes()[i] == 123
}

// httpWire statusFailure: 1 oauth 401, 2 oauth 403 insufficient_scope with scope, 3 the same without scope,
// 4 oauth 403 plain, 5 login needed (401 / 403 otherwise), 6 `HTTP status`.
pub fn status_failure_code(status: i64, oauth: bool, has_res: bool, insufficient: bool, has_scope: bool) -> i64 {
    if oauth && has_res && (status == 401 || status == 403) {
        if status == 401 { return 1; }
        if insufficient {
            if has_scope { return 2; }
            return 3;
        }
        return 4;
    }
    if status == 401 || status == 403 { return 5; }
    6
}

pub fn is_insufficient_scope(value: &str) -> bool {
    value == "insufficient_scope"
}

// ---------------------------------------------------------------- SSE reader
fn is_data_line(b: &[u8], from: usize, to: usize) -> bool {
    to - from >= 5 && b[from] == 100 && b[from + 1] == 97 && b[from + 2] == 116 && b[from + 3] == 97 && b[from + 4] == 58
}

// Reads the lines of `text` (terminators CRLF, LF, CR; a CR at the very end ends its line) and returns the joined
// `data:` payloads in order, then one trailer text: '1' or '0' (a data line is still open) followed by the joined
// text so far. `open` / `data` carry that state in; `last` also reads the unterminated rest and flushes at the end.
pub fn sse_payloads(text: &str, open: bool, data: &str, last: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut has = open;
    if open { cur.push_str(data); }
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut start = 0;
    let mut i = 0;
    while i < n {
        let c = bytes[i];
        if (c == 10 || c == 13) && text.is_char_boundary(i) && text.is_char_boundary(start) {
            if i == start {
                if has {
                    out.push(cur);
                    cur = String::new();
                    has = false;
                }
            } else if is_data_line(bytes, start, i) {
                let mut v = start + 5;
                if v < i && bytes[v] == 32 { v = v + 1; }
                if has { cur.push('\n'); }
                if text.is_char_boundary(v) { cur.push_str(&text[v..i]); }
                has = true;
            }
            let sep = if c == 13 && i + 1 < n && bytes[i + 1] == 10 { 2 } else { 1 };
            i = i + sep;
            start = i;
        } else {
            i = i + 1;
        }
    }
    if last {
        if start == n {
            if has {
                out.push(cur);
                cur = String::new();
                has = false;
            }
        } else if is_data_line(bytes, start, n) {
            let mut v = start + 5;
            if v < n && bytes[v] == 32 { v = v + 1; }
            if has { cur.push('\n'); }
            if text.is_char_boundary(v) { cur.push_str(&text[v..n]); }
            has = true;
        }
        if has {
            out.push(cur);
            cur = String::new();
            has = false;
        }
    }
    let mut tail = String::with_capacity(1 + cur.len());
    tail.push(if has { '1' } else { '0' });
    tail.push_str(&cur);
    out.push(tail);
    out
}

// Start of the unread rest after `sse_payloads` read the complete lines of `text`: just after its last terminator.
pub fn sse_rest_start(text: &str) -> i64 {
    let bytes = text.as_bytes();
    let mut i = bytes.len();
    while i > 0 {
        if bytes[i - 1] == 10 || bytes[i - 1] == 13 { return i as i64; }
        i = i - 1;
    }
    0
}

// UTF-16 units of `text` above 2 * MAX_LINE (8388608). A unit takes 1..3 UTF-8 bytes, so only the middle needs a count.
pub fn text_too_big(text: &str) -> bool {
    let n = text.len();
    if n <= 8388608 { return false; }
    if n > 25165824 { return true; }
    let bytes = text.as_bytes();
    let mut units = 0usize;
    let mut i = 0;
    while i < n {
        let c = bytes[i];
        if c >= 240 {
            units = units + 2;
        } else if c < 128 || c >= 192 {
            units = units + 1;
        }
        i = i + 1;
    }
    units > 8388608
}

// ---------------------------------------------------------------- tools()
pub fn tools_full(have: i64) -> bool {
    have >= 500
}

// After a page: another page is asked for only with a cursor, under 5 pages and under 500 tools.
pub fn tools_more(page: i64, have: i64, has_cursor: bool) -> bool {
    has_cursor && page + 1 < 5 && have < 500
}

// ---------------------------------------------------------------- usableToolName, toolInfo
pub fn usable_tool_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let n = bytes.len();
    if n == 0 { return false; }
    let mut units = 0usize;
    let mut i = 0;
    while i < n {
        let c = bytes[i];
        if c < 32 || c == 127 { return false; }
        if c == 194 && i + 1 < n && bytes[i + 1] < 160 { return false; }
        if c == 226 && i + 2 < n && bytes[i + 1] == 128 && (bytes[i + 2] == 168 || bytes[i + 2] == 169) { return false; }
        if c >= 240 {
            units = units + 2;
        } else if c < 128 || c >= 192 {
            units = units + 1;
        }
        if units > 200 { return false; }
        i = i + 1;
    }
    true
}

// Bytes of `desc` kept by `slice(0, 65536)`: whole characters up to 65536 UTF-16 units (KD-1: no split pair).
pub fn desc_keep(desc: &str) -> i64 {
    let n = desc.len();
    if n <= 65536 { return n as i64; }
    let mut units = 0usize;
    let mut i = 0;
    while i < n {
        let j = next(desc, i);
        let u = if j - i == 4 { 2 } else { 1 };
        if units + u > 65536 { break; }
        units = units + u;
        i = j;
    }
    i as i64
}

// toolInfo flags: 1 readOnly (`readOnlyHint === true`), 2 destructive is a boolean, 4 it is true, 8 title not empty.
// read_only_kind: 1 true, 0 otherwise; destructive_kind: 0 not a boolean, 1 true, 2 false.
pub fn tool_flags(title_len: i64, read_only_kind: i64, destructive_kind: i64) -> i64 {
    let mut flags = 0;
    if read_only_kind == 1 { flags = flags + 1; }
    if destructive_kind == 1 || destructive_kind == 2 { flags = flags + 2; }
    if destructive_kind == 1 { flags = flags + 4; }
    if title_len > 0 { flags = flags + 8; }
    flags
}
