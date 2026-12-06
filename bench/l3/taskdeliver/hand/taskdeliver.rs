struct Trim {
    start: usize,
    end: usize,
}

fn ascii_space(byte: u8) -> bool {
    byte == b' ' || (9 <= byte && byte <= 13)
}

fn trim_bounds(text: &str) -> Trim {
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && ascii_space(bytes[start]) {
        start += 1;
    }
    while start < end && ascii_space(bytes[end - 1]) {
        end -= 1;
    }
    Trim { start, end }
}

fn cut_offset(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte < 128 || byte >= 192 {
            let width = if byte >= 240 { 2 } else { 1 };
            if units + width > 40_000 {
                return i;
            }
            units += width;
        }
        i += 1;
    }
    i
}

pub fn request_id_shape(hex: &str) -> String {
    let mut out = String::with_capacity(36);
    out.push_str(&hex[..8]);
    out.push_str("-");
    out.push_str(&hex[8..12]);
    out.push_str("-");
    out.push_str(&hex[12..16]);
    out.push_str("-");
    out.push_str(&hex[16..20]);
    out.push_str("-");
    out.push_str(&hex[20..32]);
    out
}

pub fn delivery_text(kind: i64, a: &str, b: &str, c: &str, d: &str, prefix: &str) -> String {
    let trim = trim_bounds(prefix);
    let head = if trim.start < trim.end { trim.end - trim.start + 2 } else { 0 };
    let body = if kind == 0 {
        38 + a.len() + b.len()
    } else if kind == 1 {
        let title = if c.is_empty() { 0 } else { 8 + c.len() };
        47 + a.len() + b.len() + title + d.len()
    } else if kind == 2 {
        47 + a.len() + b.len() + c.len()
    } else if kind == 3 {
        let content_type = if c.is_empty() { 0 } else { 15 + c.len() };
        28 + content_type + d.len()
    } else {
        35 + a.len() + d.len()
    };

    let mut out = String::with_capacity(head + body);
    if trim.start < trim.end {
        out.push_str(&prefix[trim.start..trim.end]);
        out.push_str("\n\n");
    }
    if kind == 0 {
        out.push_str("[lair task event: tick]\ntask: ");
        out.push_str(a);
        out.push_str("\nevent: ");
        out.push_str(b);
    } else if kind == 1 {
        out.push_str("[lair task event: delegation]\ndelegation: ");
        out.push_str(a);
        out.push_str(" (");
        out.push_str(b);
        out.push_str(")");
        if !c.is_empty() {
            out.push_str("\ntitle: ");
            out.push_str(c);
        }
        out.push_str("\n\n");
        out.push_str(d);
    } else if kind == 2 {
        out.push_str("[lair task event: task]\ntask: ");
        out.push_str(a);
        out.push_str("\nevent: ");
        out.push_str(b);
        out.push_str("\nresult: ");
        out.push_str(c);
    } else if kind == 3 {
        out.push_str("[lair task event: webhook]");
        if !c.is_empty() {
            out.push_str("\ncontent-type: ");
            out.push_str(c);
        }
        out.push_str("\n\n");
        out.push_str(d);
    } else {
        out.push_str("[lair task event: connector]\nid: ");
        out.push_str(a);
        out.push_str("\n\n");
        out.push_str(d);
    }
    if out.len() > 40_000 {
        let end = cut_offset(&out);
        out.truncate(end);
    }
    out
}
