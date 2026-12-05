const LIMIT: usize = 1 << 40;

fn lower(c: u8) -> u8 { c.to_ascii_lowercase() }

fn ci_at(s: &str, at: usize, end: usize, lit: &str) -> bool {
    if lit.len() > end - at { return false; }
    for i in 0..lit.len() {
        if lower(s.as_bytes()[at + i]) != lit.as_bytes()[i] { return false; }
    }
    true
}

fn entity_code(s: &str, at: usize, end: usize) -> u8 {
    let n = end - at;
    if n == 3 && ci_at(s, at, end, "amp") { return 38; }
    if n == 2 && ci_at(s, at, end, "lt") { return 60; }
    if n == 2 && ci_at(s, at, end, "gt") { return 62; }
    if n == 4 && ci_at(s, at, end, "quot") { return 34; }
    if n == 4 && ci_at(s, at, end, "apos") { return 39; }
    if n == 4 && ci_at(s, at, end, "nbsp") { return 32; }
    0
}

fn digit(c: u8, radix: u32) -> i64 {
    if c.is_ascii_digit() { return i64::from(c - b'0'); }
    let c = lower(c);
    if radix == 16 && (b'a'..=b'f').contains(&c) { return i64::from(c - b'a') + 10; }
    -1
}

pub fn decode_entities(s: &str) -> String {
    let b = s.as_bytes();
    let n = b.len();
    assert!(n <= LIMIT - 4);
    let mut out = String::with_capacity(n);
    let (mut run, mut i) = (0, 0);
    while i < n {
        if b[i] == b'&' && i + 1 < n {
            let numeric = b[i + 1] == b'#';
            let mut j = i + 1;
            let mut radix = 10;
            if numeric {
                j += 1;
                if j < n && lower(b[j]) == b'x' { radix = 16; j += 1; }
            }
            let start = j;
            let mut code = 0;
            while j < n {
                if numeric {
                    let d = digit(b[j], radix);
                    if d < 0 { break; }
                    if code <= 0x10ffff { code = code * radix + d as u32; }
                } else if !lower(b[j]).is_ascii_lowercase() { break; }
                j += 1;
            }
            if j > start && j < n && b[j] == b';' {
                let named = entity_code(s, start, j);
                if numeric || named != 0 {
                    out.push_str(&s[run..i]);
                    if numeric {
                        if code > 0 && code <= 0x10ffff {
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                    } else { out.push(char::from(named)); }
                    run = j + 1;
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&s[run..]);
    out
}

fn escapes(c: u8, attr: bool) -> bool {
    matches!(c, b'&' | b'<' | b'>') || (c == b'"' && attr)
}

fn escape_piece(mut out: String, c: u8) -> String {
    out.push_str(match c {
        b'&' => "&amp;",
        b'<' => "&lt;",
        b'>' => "&gt;",
        _ => "&quot;",
    });
    out
}

fn escape_into(mut out: String, s: &str, attr: bool) -> String {
    if s.len() > (LIMIT - out.len()) / 6 { return out; }
    let mut run = 0;
    for i in 0..s.len() {
        if escapes(s.as_bytes()[i], attr) {
            out.push_str(&s[run..i]);
            out = escape_piece(out, s.as_bytes()[i]);
            run = i + 1;
        }
    }
    out.push_str(&s[run..]);
    out
}

pub fn escape_html(s: &str) -> String { escape_into(String::with_capacity(s.len()), s, false) }
pub fn escape_attr(s: &str) -> String { escape_into(String::with_capacity(s.len()), s, true) }

fn space_at(s: &str, i: usize) -> usize {
    let b = s.as_bytes();
    let c = b[i];
    if (9..=13).contains(&c) || c == 32 { return 1; }
    if c == 194 && i + 1 < b.len() && b[i + 1] == 160 { return 2; }
    if i + 2 < b.len() {
        let (d, e) = (b[i + 1], b[i + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191) { return 3; }
    }
    0
}

fn space_before(s: &str, e: usize) -> usize {
    if e >= 1 && space_at(s, e - 1) == 1 { return 1; }
    if e >= 2 && space_at(s, e - 2) == 2 { return 2; }
    if e >= 3 && space_at(s, e - 3) == 3 { return 3; }
    0
}

fn horizontal(c: u8) -> bool { c == 32 || (9..=13).contains(&c) && c != 10 }

fn collapse_into(mut out: String, s: &str, cell: bool) -> String {
    if s.len() + 4 > LIMIT - out.len() { return out; }
    let b = s.as_bytes();
    let mut lo = 0;
    let mut hi = b.len();
    while lo < hi {
        let width = space_at(s, lo);
        if width == 0 { break; }
        lo += width;
    }
    while hi > lo {
        let width = space_before(s, hi);
        if width == 0 || hi - width < lo { break; }
        hi -= width;
    }
    let mut run = lo;
    let mut i = lo;
    let mut after_lf = false;
    while i < hi {
        if horizontal(b[i]) || b[i] == 10 {
            out.push_str(&s[run..i]);
            let is_lf = b[i] == 10;
            i += 1;
            if !is_lf {
                while i < hi && horizontal(b[i]) { i += 1; }
                if !after_lf && i < hi && b[i] != 10 { out.push(' '); }
            } else if !cell {
                out.push('\n');
            } else if !after_lf {
                out.push(' ');
            }
            after_lf = is_lf || (after_lf && i < hi && b[i] == 10);
            run = i;
        } else {
            after_lf = false;
            i += 1;
        }
    }
    out.push_str(&s[run..hi]);
    out
}

pub fn collapse_text(s: &str) -> String { collapse_into(String::with_capacity(s.len()), s, false) }

fn list(k: i64) -> bool { k == 10 || k == 11 }
fn heading(k: i64) -> bool { (2..=7).contains(&k) }
fn section(k: i64) -> bool { (14..=16).contains(&k) }

fn push_tag(mut out: String, k: i64) -> String {
    out.push_str(match k {
        1 => "p", 2 => "h1", 3 => "h2", 4 => "h3", 5 => "h4", 6 => "h5", 7 => "h6",
        10 => "ul", 11 => "ol", 12 => "li", 13 => "table",
        14 => "thead", 15 => "tbody", 16 => "tfoot", 17 => "tr", 18 => "td", 19 => "th",
        20 => "strong", 21 => "em", 22 => "u", 23 => "sup", 24 => "sub", 25 => "a",
        _ => "",
    });
    out
}

// An invalid range has no children. Validate before converting or adding.
fn children(node: usize, first: &[i64], count: &[i64], n: usize) -> [usize; 2] {
    let a = first[node];
    let c = count[node];
    if a <= node as i64 || a > n as i64 || c <= 0 || c > n as i64 - a { return [n, n]; }
    [a as usize, (a + c) as usize]
}

fn shape(kind: &[i64], first: &[i64], count: &[i64], text: &[String]) -> bool {
    first.len() == kind.len() && count.len() == kind.len() && text.len() == kind.len()
}

fn append(mut out: String, text: &str) -> String {
    if text.len() <= LIMIT - out.len() { out.push_str(text); }
    out
}

fn inline_into(mut out: String, kind: &[i64], first: &[i64], count: &[i64], text: &[String],
               node: usize, skip: bool) -> String {
    let base = out.len();
    let [start, end] = children(node, first, count, kind.len());
    for i in start..end {
        if out.len() > LIMIT - 8 { return out; }
        let k = kind[i];
        if k == 0 {
            out = append(out, &text[i]);
        } else if !skip || !list(k) {
            if k == 8 { out.push('\n'); }
            else if k == 9 { out.push_str("[그림]"); }
            else {
                if (k == 1 || k == 12 || k == 28) && out.len() > base && out.as_bytes()[out.len() - 1] != 10 {
                    out.push(' ');
                }
                out = inline_into(out, kind, first, count, text, i, skip);
            }
        }
    }
    out
}

pub fn inline_text(kind: &[i64], first: &[i64], count: &[i64], text: &[String], node: i64, skip: bool) -> String {
    if node < 0 || node as usize >= kind.len() || !shape(kind, first, count, text) { return String::new(); }
    inline_into(String::new(), kind, first, count, text, node as usize, skip)
}

fn separators_only(s: &str) -> bool {
    let b = s.as_bytes();
    if b.is_empty() { return false; }
    let mut i = 0;
    while i + 3 <= b.len() && b[i] == 32 && b[i + 1] == 124 && b[i + 2] == 32 { i += 3; }
    i == b.len()
}

fn row_text(kind: &[i64], first: &[i64], count: &[i64], text: &[String], node: usize) -> String {
    let [start, end] = children(node, first, count, kind.len());
    let mut row = String::new();
    let mut cell = false;
    for i in start..end {
        if kind[i] == 18 || kind[i] == 19 {
            if row.len() > LIMIT - 3 { return row; }
            if cell { row.push_str(" | "); }
            let value = inline_into(String::new(), kind, first, count, text, i, false);
            row = collapse_into(row, &value, true);
            cell = true;
        }
    }
    if separators_only(&row) { return String::new(); }
    row
}

pub fn block_text(kind: &[i64], first: &[i64], count: &[i64], text: &[String], node: i64, block: i64) -> String {
    if node < 0 || node as usize >= kind.len() || !shape(kind, first, count, text)
        || !(1..=4).contains(&block) { return String::new(); }
    let raw = if block == 4 { row_text(kind, first, count, text, node as usize) }
        else { inline_into(String::new(), kind, first, count, text, node as usize, block == 3) };
    collapse_text(&raw)
}

// Modes: normal, list item, nested list, table row.
fn collect_node(mut out: Vec<i64>, kind: &[i64], first: &[i64], count: &[i64], text: &[String],
                node: usize, mode: i64) -> Vec<i64> {
    let k = kind[node];
    if k == 0 || (mode == 2 && !list(k)) || (mode == 3 && k != 17 && !section(k)) { return out; }
    let mut next = 0;
    let mut block = 0;
    if mode == 3 {
        if k == 17 { block = 4; } else { next = 3; }
    } else if mode == 1 && k == 12 {
        block = 3;
        next = 2;
    } else if k == 1 { block = 1; }
    else if heading(k) { block = 2; }
    else if list(k) { next = 1; }
    else if k == 13 { next = 3; }
    if block != 0 {
        let clean = block_text(kind, first, count, text, node as i64, block);
        if !clean.is_empty() && out.len() <= LIMIT - 2 {
            out.push(node as i64);
            out.push(block);
        }
        if block != 3 { return out; }
    }
    let [start, end] = children(node, first, count, kind.len());
    for i in start..end { out = collect_node(out, kind, first, count, text, i, next); }
    out
}

pub fn collect_blocks(roots: i64, kind: &[i64], first: &[i64], count: &[i64], text: &[String]) -> Vec<i64> {
    let mut out = Vec::new();
    if roots <= 0 || roots as usize > kind.len() || !shape(kind, first, count, text) { return out; }
    for i in 0..roots as usize { out = collect_node(out, kind, first, count, text, i, 0); }
    out
}

fn span_into(mut out: String, name: &str, value: &str) -> String {
    if value.is_empty() || value.len() > 3 || name.len() + 7 > LIMIT - out.len() { return out; }
    for i in 0..value.len() {
        if !value.as_bytes()[i].is_ascii_digit() { return out; }
    }
    out.push_str(name);
    out.push_str(value);
    out.push('"');
    out
}

fn https(s: &str) -> bool { ci_at(s, 0, s.len(), "https://") }

fn anchor_href(out: String, href: &str) -> String {
    if href.len() * 6 + 40 > LIMIT - out.len() { return out; }
    escape_into(out, href, true)
}

fn render_node(mut out: String, kind: &[i64], first: &[i64], count: &[i64], text: &[String],
               colspan: &[String], rowspan: &[String], href: &[String], numbers: &[i64],
               node: usize, in_cell: bool) -> String {
    if out.len() > LIMIT - 128 { return out; }
    let k = kind[node];
    if k == 0 { return escape_into(out, &text[node], false); }
    if k == 8 { out.push_str("<br>"); return out; }
    if k == 9 { out.push_str("[그림]"); return out; }
    if k == 26 || k == 27 { return out; }
    let number = numbers[node];
    let paragraph = k == 1 || heading(k);
    if paragraph && number == 0 && !in_cell { return out; }
    let cell = k == 18 || k == 19;
    let tagged = (1..=7).contains(&k) || (10..=25).contains(&k);
    let anchor = k == 25 && https(&href[node]);
    let wrap = tagged && (k != 12 || number != 0) && (k != 25 || anchor);
    if wrap {
        out.push('<');
        out = push_tag(out, k);
        if number != 0 && (paragraph || k == 12 || k == 17) {
            out.push_str(" data-block=\"");
            use std::fmt::Write;
            write!(out, "{number}").unwrap();
            out.push('"');
        }
        if cell {
            out = span_into(out, " colspan=\"", &colspan[node]);
            out = span_into(out, " rowspan=\"", &rowspan[node]);
        }
        if anchor {
            out.push_str(" href=\"");
            out = anchor_href(out, &href[node]);
            out.push_str("\" rel=\"noopener noreferrer\"");
        }
        out.push('>');
    }
    let [start, end] = children(node, first, count, kind.len());
    if k != 12 || number != 0 {
        for i in start..end {
            if k != 12 || !list(kind[i]) {
                out = render_node(out, kind, first, count, text, colspan, rowspan, href, numbers, i,
                                  k != 12 && (in_cell || cell));
            }
        }
    }
    if k == 12 {
        for i in start..end {
            if list(kind[i]) {
                out = render_node(out, kind, first, count, text, colspan, rowspan, href, numbers, i, false);
            }
        }
    }
    if wrap && out.len() <= LIMIT - 12 {
        out.push_str("</");
        out = push_tag(out, k);
        out.push('>');
    }
    out
}

pub fn render_html(roots: i64, kind: &[i64], first: &[i64], count: &[i64], text: &[String],
                   colspan: &[String], rowspan: &[String], href: &[String], numbers: &[i64]) -> String {
    let mut out = String::new();
    let n = kind.len();
    if roots <= 0 || roots as usize > n || !shape(kind, first, count, text)
        || colspan.len() != n || rowspan.len() != n || href.len() != n || numbers.len() != n { return out; }
    for i in 0..roots as usize {
        out = render_node(out, kind, first, count, text, colspan, rowspan, href, numbers, i, false);
    }
    out
}
