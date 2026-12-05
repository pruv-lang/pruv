pub fn phase_label_code(phase: i64, update: bool, waiting_terminals: i64) -> i64 {
    if phase == 0 {
        if update && waiting_terminals != 0 { return 0; }
        if update { return 1; }
        return 2;
    }
    if 1 <= phase && phase <= 3 {
        if update { return phase + 2; }
        return phase + 5;
    }
    if update { return 9; }
    10
}

fn at(text: &str, i: usize, needle: &str) -> bool {
    if needle.len() > text.len() - i { return false; }
    let mut j = 0;
    while j < needle.len() {
        if text.as_bytes()[i + j] != needle.as_bytes()[j] { return false; }
        j += 1;
    }
    true
}

fn find(text: &str, start: usize, needle: &str) -> usize {
    let mut i = start;
    while i < text.len() {
        if at(text, i, needle) { return i; }
        i += 1;
    }
    i
}

fn replace_literal(text: &str, needle: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = find(text, copied, needle);
    while i < text.len() {
        out.push_str(&text[copied..i]);
        out.push_str(replacement);
        copied = i + needle.len();
        i = find(text, copied, needle);
    }
    out.push_str(&text[copied..]);
    out
}

fn hex_digit(byte: u8) -> u32 {
    if b'0' <= byte && byte <= b'9' { return u32::from(byte - b'0'); }
    if b'A' <= byte && byte <= b'F' { return u32::from(byte - b'A') + 10; }
    if b'a' <= byte && byte <= b'f' { return u32::from(byte - b'a') + 10; }
    16
}

// 65536 signals a mismatch.
fn escaped_unit(text: &str, i: usize) -> u32 {
    if text.len() - i < 7 || !at(text, i, "_x") || text.as_bytes()[i + 6] != b'_' {
        return 65536;
    }
    let mut value = 0;
    let mut j = 2;
    while j < 6 {
        let digit = hex_digit(text.as_bytes()[i + j]);
        if digit == 16 { return 65536; }
        value = value * 16 + digit;
        j += 1;
    }
    value
}

fn decode_units(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    while i < text.len() {
        let mut value = escaped_unit(text, i);
        if value == 65536 {
            i += 1;
        } else {
            out.push_str(&text[copied..i]);
            i += 7;
            if 55296 <= value && value <= 56319 {
                let low = escaped_unit(text, i);
                if 56320 <= low && low <= 57343 {
                    value = 65536 + (value - 55296) * 1024 + low - 56320;
                    i += 7;
                }
            }
            if 55296 <= value && value <= 57343 { value = 65533; }
            out.push(char::from_u32(value).unwrap());
            copied = i;
        }
    }
    out.push_str(&text[copied..]);
    out
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    while i < text.len() {
        let mut width = 0;
        let mut value = '&';
        if at(text, i, "&lt;") { width = 4; value = '<'; }
        if at(text, i, "&gt;") { width = 4; value = '>'; }
        if at(text, i, "&quot;") { width = 6; value = '"'; }
        if at(text, i, "&apos;") { width = 6; value = '\''; }
        if at(text, i, "&amp;") { width = 5; }
        if width == 0 {
            i += 1;
        } else {
            out.push_str(&text[copied..i]);
            out.push(value);
            i += width;
            copied = i;
        }
    }
    out.push_str(&text[copied..]);
    out
}

pub fn unescape_clixml(text: &str) -> String {
    let paired = replace_literal(text, "_x000D__x000A_", "\n");
    let lf = replace_literal(&paired, "_x000A_", "\n");
    let cr = replace_literal(&lf, "_x000D_", "");
    let units = decode_units(&cr);
    decode_entities(&units)
}

fn whitespace_width(text: &str, i: usize) -> usize {
    if i == text.len() { return 0; }
    let a = text.as_bytes()[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if a == 194 && text.len() - i >= 2 && text.as_bytes()[i + 1] == 160 { return 2; }
    if 224 <= a && a <= 239 && text.len() - i >= 3 {
        let b = text.as_bytes()[i + 1];
        let c = text.as_bytes()[i + 2];
        if (a == 225 && b == 154 && c == 128)
            || (a == 226 && b == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && b == 129 && c == 159)
            || (a == 227 && b == 128 && c == 128)
            || (a == 239 && b == 187 && c == 191) { return 3; }
    }
    0
}

fn word(byte: u8) -> bool {
    return (b'0' <= byte && byte <= b'9') || (b'A' <= byte && byte <= b'Z')
        || (b'a' <= byte && byte <= b'z') || byte == b'_';
}

fn has_attribute(open: &str, start: usize, key: &str) -> bool {
    let mut i = start;
    while i < open.len() {
        if (i == 0 || !word(open.as_bytes()[i - 1])) && at(open, i, key) { return true; }
        i += 1;
    }
    false
}

fn remove_progress(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut copied = 0;
    let mut i = find(inner, copied, "<Obj");
    while i < inner.len() {
        let after = i + 4;
        let mut next = i + 1;
        let space = whitespace_width(inner, after);
        if space != 0 {
            let open = find(inner, after, ">");
            if open < inner.len() && has_attribute(&inner[i..open], 4 + space, "S=\"progress\"") {
                let close = find(inner, open + 1, "</Obj>");
                if close < inner.len() {
                    out.push_str(&inner[copied..i]);
                    copied = close + 6;
                    next = copied;
                }
            }
        }
        i = find(inner, next, "<Obj");
    }
    out.push_str(&inner[copied..]);
    out
}

struct Element {
    body: usize,
    close: usize,
    end: usize,
}

// Equal start and end signal a mismatch.
fn s_element(inner: &str, i: usize) -> Element {
    if at(inner, i, "<S>") || (at(inner, i, "<S") && whitespace_width(inner, i + 2) != 0) {
        let open = find(inner, i + 2, ">");
        if open < inner.len() && inner.as_bytes()[open - 1] != b'/' {
            let close = find(inner, open + 1, "</S>");
            if close < inner.len() {
                return Element { body: open + 1, close, end: close + 4 };
            }
        }
    }
    Element { body: i, close: i, end: i }
}

fn without_s(inner: &str) -> String {
    let mut rest = String::with_capacity(inner.len());
    let mut copied = 0;
    let mut i = find(inner, copied, "<S");
    while i < inner.len() {
        let element = s_element(inner, i);
        let mut next = i + 1;
        if element.end != i {
            rest.push_str(&inner[copied..i]);
            copied = element.end;
            next = copied;
        }
        i = find(inner, next, "<S");
    }
    rest.push_str(&inner[copied..]);
    rest
}

fn only_tags_and_whitespace(rest: &str) -> bool {
    let mut i = 0;
    while i < rest.len() {
        let width = whitespace_width(rest, i);
        if width != 0 {
            i += width;
        } else {
            if rest.as_bytes()[i] != b'<' { return false; }
            let close = find(rest, i + 1, ">");
            if close == rest.len() { return false; }
            i = close + 1;
        }
    }
    true
}

fn join_s(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut seen = false;
    let mut i = find(inner, 0, "<S");
    while i < inner.len() {
        let element = s_element(inner, i);
        let mut next = i + 1;
        if element.end != i {
            if seen { out.push('\n'); }
            let decoded = unescape_clixml(&inner[element.body..element.close]);
            out.push_str(&decoded);
            seen = true;
            next = element.end;
        }
        i = find(inner, next, "<S");
    }
    out
}

fn clixml_block(block: &str, open_end: usize) -> String {
    let open = &block[..open_end];
    if !has_attribute(open, 0, "Version=")
        || !has_attribute(open, 0, "xmlns=\"http://schemas.microsoft.com/powershell/2004/04\"") {
        return block.to_owned();
    }
    let inner = remove_progress(&block[open_end..block.len() - 7]);
    let rest = without_s(&inner);
    if !only_tags_and_whitespace(&rest) { return unescape_clixml(block); }
    join_s(&inner)
}

fn replace_blocks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = find(text, copied, "<Objs");
    while i < text.len() {
        let after = i + 5;
        let mut next = i + 1;
        if at(text, after, ">") || whitespace_width(text, after) != 0 {
            let open = find(text, after, ">");
            if open < text.len() {
                let close = find(text, open + 1, "</Objs>");
                if close < text.len() {
                    out.push_str(&text[copied..i]);
                    copied = close + 7;
                    let block = clixml_block(&text[i..copied], open + 1 - i);
                    out.push_str(&block);
                    next = copied;
                }
            }
        }
        i = find(text, next, "<Objs");
    }
    out.push_str(&text[copied..]);
    out
}

fn line_start(text: &str, i: usize) -> bool {
    return i == 0 || text.as_bytes()[i - 1] == b'\n' || text.as_bytes()[i - 1] == b'\r'
        || (i >= 3 && (at(text, i - 3, "\u{2028}") || at(text, i - 3, "\u{2029}")));
}

fn horizontal_end(text: &str, start: usize) -> usize {
    let mut i = start;
    while i < text.len() && (text.as_bytes()[i] == b' ' || text.as_bytes()[i] == b'\t') {
        i += 1;
    }
    i
}

fn remove_markers(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    while i < text.len() {
        let mut next = i + 1;
        if line_start(text, i) {
            let marker = horizontal_end(text, i);
            if at(text, marker, "#< CLIXML") {
                out.push_str(&text[copied..i]);
                copied = horizontal_end(text, marker + 9);
                if at(text, copied, "\r") { copied += 1; }
                if at(text, copied, "\n") { copied += 1; }
                next = copied;
            }
        }
        i = next;
    }
    out.push_str(&text[copied..]);
    out
}

fn collapse_newlines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = find(text, copied, "\n\n\n");
    while i < text.len() {
        out.push_str(&text[copied..i]);
        out.push_str("\n\n");
        copied = i + 3;
        while at(text, copied, "\n") { copied += 1; }
        i = find(text, copied, "\n\n\n");
    }
    out.push_str(&text[copied..]);
    out
}

fn trim_js(text: &str) -> String {
    let mut start = 0;
    let mut width = whitespace_width(text, start);
    while width != 0 {
        start += width;
        width = whitespace_width(text, start);
    }
    let mut end = start;
    let mut i = start;
    let mut in_text = false;
    while i < text.len() {
        width = whitespace_width(text, i);
        if width == 0 {
            in_text = true;
            i += 1;
        } else {
            if in_text { end = i; }
            in_text = false;
            i += width;
        }
    }
    if in_text { end = text.len(); }
    text[start..end].to_owned()
}

pub fn readable_tail(raw: &str) -> String {
    let blocks = replace_blocks(raw);
    let markers = remove_markers(&blocks);
    let lf = replace_literal(&markers, "\r\n", "\n");
    let collapsed = collapse_newlines(&lf);
    trim_js(&collapsed)
}

pub fn install_tail(has_note: bool, has_body: bool, body: &str, note_text: &str, main_text: &str) -> String {
    if has_note && has_body {
        let mut out = String::with_capacity(body.len() + 1 + note_text.len());
        out.push_str(body);
        out.push_str("\n");
        out.push_str(note_text);
        return out;
    }
    main_text.to_owned()
}

pub fn searched_text(parts: &[String], fallback: &str) -> String {
    if parts.is_empty() { return fallback.to_owned(); }
    let mut capacity = 0;
    let mut i = 0;
    while i < parts.len() {
        let part = &parts[i];
        if part.is_empty() { return fallback.to_owned(); }
        capacity += part.len();
        if i != 0 { capacity += 2; }
        i += 1;
    }
    let mut out = String::with_capacity(capacity);
    i = 0;
    while i < parts.len() {
        let part = &parts[i];
        if i != 0 { out.push_str(", "); }
        out.push_str(part);
        i += 1;
    }
    out
}
