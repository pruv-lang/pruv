use std::fmt::Write;

pub fn console_max() -> usize { return 4096; }
pub fn styles_per_line() -> usize { return 4; }
pub fn diag_line_max() -> usize { return 300; }

fn ws_len(bytes: &[u8], i: usize) -> usize {
    if i >= bytes.len() {
        return 0;
    }
    let a: u8 = bytes[i];
    if a == 32 || (a >= 9 && a <= 13) {
        return 1;
    }
    if bytes.len() - i >= 2 && a == 194 && bytes[i + 1] == 160 {
        return 2;
    }
    if bytes.len() - i >= 3 {
        let b: u8 = bytes[i + 1];
        let c: u8 = bytes[i + 2];
        if (a == 225 && b == 154 && c == 128)
            || (a == 226 && b == 128 && ((c >= 128 && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && b == 129 && c == 159)
            || (a == 227 && b == 128 && c == 128)
            || (a == 239 && b == 187 && c == 191) {
            return 3;
        }
    }
    return 0;
}

// Strings follow the Pruv catalogue limit of 2^40 bytes.
fn append(mut out: String, text: &str) -> String {
    if out.len() + text.len() <= 1099511627776 {
        out.push_str(text);
    }
    return out;
}

// Emit the slice before a pending whitespace run only when that run holds a newline.
fn one_line_into(mut out: String, text: &str) -> String {
    let bytes: &[u8] = text.as_bytes();
    let n: usize = bytes.len();
    let mut i: usize = 0;
    let mut chunk: usize = 0;
    let mut end: usize = 0;
    let mut newline: bool = false;
    while i < n {
        let width: usize = ws_len(bytes, i);
        if width > 0 && width <= n - i {
            if bytes[i] == 10 {
                newline = true;
            }
            i = i + width;
        } else {
            if end == 0 {
                chunk = i;
            } else if newline {
                if text.is_char_boundary(chunk) && text.is_char_boundary(end) {
                    out = append(out, &text[chunk..end]);
                }
                out = append(out, " ");
                chunk = i;
            }
            newline = false;
            i = i + 1;
            end = i;
        }
    }
    if text.is_char_boundary(chunk) && text.is_char_boundary(end) {
        out = append(out, &text[chunk..end]);
    }
    return out;
}

pub fn one_line(text: &str) -> String {
    return one_line_into(String::new(), text);
}

// Track the last non-whitespace byte of each line; a trailing empty line is emitted too.
fn quote_with_separator(mut out: String, text: &str, first_separator: &str) -> String {
    let bytes: &[u8] = text.as_bytes();
    let n: usize = bytes.len();
    let mut first: bool = true;
    let mut start: usize = 0;
    let mut end: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let byte: u8 = bytes[i];
        if byte == 13 || byte == 10 {
            if first {
                out = append(out, first_separator);
            } else {
                out = append(out, "\n");
            }
            out = append(out, ">");
            if start < end && text.is_char_boundary(start) && text.is_char_boundary(end) {
                out = append(out, " ");
                out = append(out, &text[start..end]);
            }
            first = false;
            i = i + 1;
            if byte == 13 && i < n && bytes[i] == 10 {
                i = i + 1;
            }
            start = i;
            end = i;
        } else {
            let width: usize = ws_len(bytes, i);
            if width > 0 && width <= n - i {
                i = i + width;
            } else {
                i = i + 1;
                end = i;
            }
        }
    }
    if first {
        out = append(out, first_separator);
    } else {
        out = append(out, "\n");
    }
    out = append(out, ">");
    if start < end && text.is_char_boundary(start) && text.is_char_boundary(end) {
        out = append(out, " ");
        out = append(out, &text[start..end]);
    }
    return out;
}

fn quote_into(out: String, text: &str) -> String {
    return quote_with_separator(out, text, "\n");
}

pub fn browser_quote(head: &str, note: &str, lines: &[String]) -> String {
    let mut out: String = String::new();
    out = append(out, head);
    out = append(out, "\n");
    out = append(out, note);
    let mut i: usize = 0;
    while i < lines.len() {
        out = quote_into(out, &lines[i]);
        i = i + 1;
    }
    return out;
}

pub fn pick_block(
    head_pre: &str, head_post: &str, no_url: &str, url: &str, quote_note: &str,
    selector_pre: &str, selector_post: &str, selector: &str,
    tag_pre: &str, tag_post: &str, tag: &str, text: &str,
    component_pre: &str, component_post: &str, component: &str,
    source_pre: &str, source_post: &str, source: &str, size_line: &str, css_label: &str,
    names: &[String], values: &[String], html: &str, memo: &str,
) -> String {
    let mut out: String = String::new();
    out = one_line_into(out, memo);
    if out.len() > 0 {
        out = append(out, "\n");
    }
    out = append(out, head_pre);
    let before: usize = out.len();
    out = one_line_into(out, url);
    if out.len() == before {
        out = append(out, no_url);
    }
    out = append(out, head_post);
    out = append(out, "\n");
    out = append(out, quote_note);

    let mut line: String = String::new();
    line = append(line, selector_pre);
    line = one_line_into(line, selector);
    line = append(line, selector_post);
    out = quote_into(out, &line);

    line = String::new();
    line = append(line, tag_pre);
    line = append(line, "<");
    line = append(line, tag);
    line = append(line, ">");
    if text.len() > 0 {
        line = append(line, " ");
        line = one_line_into(line, text);
    }
    line = append(line, tag_post);
    out = quote_into(out, &line);

    if component.len() > 0 {
        line = String::new();
        line = append(line, component_pre);
        line = one_line_into(line, component);
        if source.len() > 0 {
            line = append(line, " (");
            line = one_line_into(line, source);
            line = append(line, ")");
        }
        line = append(line, component_post);
        out = quote_into(out, &line);
    } else if source.len() > 0 {
        line = String::new();
        line = append(line, source_pre);
        line = one_line_into(line, source);
        line = append(line, source_post);
        out = quote_into(out, &line);
    }
    out = quote_into(out, size_line);

    let mut i: usize = 0;
    let mut column: usize = 0;
    while i < names.len() && i < values.len() {
        if column == 0 {
            line = String::new();
            if i == 0 {
                line = append(line, css_label);
            }
        } else {
            line = append(line, "; ");
        }
        line = append(line, &names[i]);
        line = append(line, ": ");
        line = one_line_into(line, &values[i]);
        i = i + 1;
        column = column + 1;
        if column == styles_per_line() || i == names.len() || i == values.len() {
            out = quote_into(out, &line);
            column = 0;
        }
    }
    if html.len() > 0 {
        out = quote_into(out, "HTML:");
        out = quote_into(out, html);
    }
    return out;
}

pub fn picks_text(blocks: &[String]) -> String {
    let mut out: String = String::new();
    let mut i: usize = 0;
    while i < blocks.len() {
        if i > 0 {
            out = append(out, "\n\n");
        }
        out = append(out, &blocks[i]);
        i = i + 1;
    }
    return out;
}

pub fn pick_memo_lines(notes: &[String], pre: &str, mid: &str, post: &str) -> String {
    let mut out: String = String::new();
    let mut i: usize = 0;
    while i < notes.len() {
        let memo: String = one_line(&notes[i]);
        i = i + 1;
        if memo.len() > 0 {
            if out.len() > 0 {
                out = append(out, "\n");
            }
            out = append(out, pre);
            if out.len() <= 1099511627756 {
                write!(&mut out, "{}", i).unwrap();
            }
            out = append(out, mid);
            out = append(out, &memo);
            out = append(out, post);
        }
    }
    return out;
}

pub fn selection_inline(text: &str, url: &str, title: &str, from_pre: &str, from_post: &str) -> String {
    let mut out: String = quote_with_separator(String::new(), text, "");
    out = append(out, "\n");
    out = append(out, from_pre);
    let before: usize = out.len();
    out = one_line_into(out, title);
    if out.len() > before && url.len() > 0 {
        out = append(out, " · ");
    }
    out = append(out, url);
    out = append(out, from_post);
    return out;
}

pub fn selection_markdown(
    head_line: &str, title_pre: &str, title_post: &str, no_title: &str,
    quote_note: &str, title: &str, text: &str,
) -> String {
    let mut out: String = String::new();
    out = append(out, head_line);
    out = append(out, "\n");
    out = append(out, title_pre);
    let before: usize = out.len();
    out = one_line_into(out, title);
    if out.len() == before {
        out = append(out, no_title);
    }
    out = append(out, title_post);
    out = append(out, "\n");
    out = append(out, quote_note);
    return quote_into(out, text);
}

// Only a UTF-8 lead byte carries UTF-16 units.
fn byte_units(byte: u8) -> usize {
    if byte >= 240 {
        return 2;
    }
    if byte < 128 || byte >= 192 {
        return 1;
    }
    return 0;
}

fn diag_clip(line: &str) -> Option<String> {
    let bytes: &[u8] = line.as_bytes();
    let mut i: usize = 0;
    let mut units: usize = 0;
    while i < bytes.len() {
        units = units + byte_units(bytes[i]);
        if units > diag_line_max() && line.is_char_boundary(i) {
            let mut out: String = String::new();
            out = append(out, &line[0..i]);
            return Some(append(out, "…"));
        }
        i = i + 1;
    }
    return None;
}

pub fn diag_line(text: &str) -> String {
    let line: String = one_line(text);
    match diag_clip(&line) {
        Some(clipped) => { return clipped; }
        None => { return line; }
    }
}

pub struct Tail {
    pub start: usize,
    pub omitted: usize,
}

pub fn console_tail(body: &str) -> Tail {
    let bytes: &[u8] = body.as_bytes();
    let n: usize = bytes.len();
    if n <= console_max() {
        return Tail { start: 0, omitted: 0 };
    }
    let mut start: usize = n;
    let mut i: usize = n;
    let mut units: usize = 0;
    while i > 0 && units < console_max() {
        i = i - 1;
        let width: usize = byte_units(bytes[i]);
        if units + width > console_max() {
            break;
        }
        units = units + width;
        if width > 0 && body.is_char_boundary(i) {
            start = i;
        }
    }
    if start == 0 {
        return Tail { start: 0, omitted: 0 };
    }
    let mut p: usize = start;
    while p < n && bytes[p] != 10 {
        p = p + 1;
    }
    if p < n && p + 1 < n && body.is_char_boundary(p + 1) {
        start = p + 1;
    }
    let mut omitted: usize = 0;
    i = 0;
    while i < start {
        omitted = omitted + byte_units(bytes[i]);
        i = i + 1;
    }
    return Tail { start: start, omitted: omitted };
}
