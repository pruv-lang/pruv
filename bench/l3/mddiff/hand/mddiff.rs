pub fn max_total_chars() -> usize { 600000 }
pub fn max_label_versions() -> usize { 9 }
pub fn comment_quote_max() -> usize { 500 }
pub fn comment_context_max() -> usize { 32 }

fn ceil_item(u2i: &[i64], unit: usize) -> i64 {
    if unit > 0 && unit < u2i.len() - 1 && u2i[unit - 1] == u2i[unit] {
        return u2i[unit] + 1;
    }
    return u2i[unit];
}

pub fn diff_ranges(from_a: &[i64], to_a: &[i64], from_b: &[i64], to_b: &[i64],
                   u2i_a: &[i64], u2i_b: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(4 * from_a.len());
    let mut pa = 0;
    let mut pb = 0;
    let mut i = 0;
    while i < from_a.len() {
        let fa = u2i_a[from_a[i] as usize].max(pa);
        let ca = ceil_item(u2i_a, to_a[i] as usize);
        let ta = ca.max(fa);
        let fb = u2i_b[from_b[i] as usize].max(pb);
        let cb = ceil_item(u2i_b, to_b[i] as usize);
        let tb = cb.max(fb);
        if ta != fa || tb != fb {
            out.push(fa);
            out.push(ta);
            out.push(fb);
            out.push(tb);
            pa = ta;
            pb = tb;
        }
        i += 1;
    }
    return out;
}

pub fn compare_blocks(types_a: &[i64], types_b: &[i64], from_a: &[i64], to_a: &[i64],
                      from_b: &[i64], to_b: &[i64], u2i_a: &[i64], u2i_b: &[i64]) -> Vec<i64> {
    let ranges = diff_ranges(from_a, to_a, from_b, to_b, u2i_a, u2i_b);
    let mut ops = Vec::new();
    let mut ia = 0;
    let mut ib = 0;
    let mut r = 0;
    while r <= ranges.len() {
        let mut fa = types_a.len();
        let mut ta = fa;
        let mut fb = types_b.len();
        let mut tb = fb;
        if r < ranges.len() {
            fa = ranges[r] as usize;
            ta = ranges[r + 1] as usize;
            fb = ranges[r + 2] as usize;
            tb = ranges[r + 3] as usize;
        }
        while ia < fa && ib < fb {
            ops.push(0);
            ops.push(ia as i64);
            ops.push(ib as i64);
            ia += 1;
            ib += 1;
        }
        let mut p = fa;
        let mut j = fb;
        while j < tb {
            let mut q = p;
            while q < ta && types_a[q] != types_b[j] { q += 1; }
            if q < ta {
                let mut k = p;
                while k < q {
                    ops.push(3);
                    ops.push(k as i64);
                    ops.push(-1);
                    k += 1;
                }
                ops.push(1);
                ops.push(q as i64);
                ops.push(j as i64);
                p = q + 1;
            } else {
                ops.push(2);
                ops.push(-1);
                ops.push(j as i64);
            }
            j += 1;
        }
        let mut k = p;
        while k < ta {
            ops.push(3);
            ops.push(k as i64);
            ops.push(-1);
            k += 1;
        }
        ia = ta;
        ib = tb;
        r += 4;
    }
    return ops;
}

fn byte_units(byte: u8) -> usize {
    if byte < 128 { return 1; }
    if byte < 192 { return 0; }
    if byte < 240 { return 1; }
    return 2;
}

fn unit_count(text: &str) -> usize {
    let mut units = 0;
    let mut i = 0;
    while i < text.len() {
        units += byte_units(text.as_bytes()[i]);
        i += 1;
    }
    return units;
}

pub fn exceeds_limit(before: &str, now: &str) -> bool {
    return unit_count(before) + unit_count(now) > max_total_chars();
}

pub fn label_indexes(texts: &[String], types: &[i64], type_ends: &[i64], from_a: &[i64],
                     to_a: &[i64], from_b: &[i64], to_b: &[i64], change_ends: &[i64],
                     u2i_a: &[i64], u2i_a_ends: &[i64], u2i_b: &[i64], u2i_b_ends: &[i64]) -> Vec<i64> {
    if texts.len() < 2 || texts.len() - 1 > max_label_versions() { return Vec::new(); }
    let mut total = 0;
    let mut v = 0;
    while v < texts.len() {
        let units = unit_count(&texts[v]);
        if units > max_total_chars() - total { return Vec::new(); }
        total += units;
        v += 1;
    }
    let mut labels = vec![0; type_ends[0] as usize];
    let mut type_start = 0;
    let mut change_start = 0;
    let mut a_start = 0;
    let mut b_start = 0;
    v = 1;
    while v < texts.len() {
        let mid = type_ends[v - 1] as usize;
        let end = type_ends[v] as usize;
        let change_end = change_ends[v - 1] as usize;
        let a_end = u2i_a_ends[v - 1] as usize;
        let b_end = u2i_b_ends[v - 1] as usize;
        let mut next = vec![v as i64; end - mid];
        let ops = compare_blocks(&types[type_start..mid], &types[mid..end],
            &from_a[change_start..change_end], &to_a[change_start..change_end],
            &from_b[change_start..change_end], &to_b[change_start..change_end],
            &u2i_a[a_start..a_end], &u2i_b[b_start..b_end]);
        let mut i = 0;
        while i < ops.len() {
            if ops[i] == 0 { next[ops[i + 2] as usize] = labels[ops[i + 1] as usize]; }
            i += 3;
        }
        labels = next;
        type_start = mid;
        change_start = change_end;
        a_start = a_end;
        b_start = b_end;
        v += 1;
    }
    return labels;
}

#[derive(Clone, Copy)]
pub struct Anchor { pub from: usize, pub to: usize, pub prefix: usize, pub suffix: usize }
#[derive(Clone, Copy)]
pub struct DocumentAnchor {
    pub span: Anchor, pub from_units: usize, pub to_units: usize, pub line: usize,
}
#[derive(Clone, Copy)]
pub struct Spot { pub from: usize, pub to: usize }

fn char_width(byte: u8) -> usize {
    if byte < 192 { return 1; }
    if byte < 224 { return 2; }
    if byte < 240 { return 3; }
    return 4;
}

fn before_context(text: &str, at: usize) -> usize {
    let mut pos = at;
    let mut left = comment_context_max();
    while pos > 0 && left > 0 {
        let mut start = pos - 1;
        while start > 0 && text.as_bytes()[start] >= 128 && text.as_bytes()[start] < 192 {
            start -= 1;
        }
        let units = byte_units(text.as_bytes()[start]);
        if units > left { break; }
        pos = start;
        left -= units;
    }
    return pos;
}

fn after_context(text: &str, at: usize) -> usize {
    let mut pos = at;
    let mut left = comment_context_max();
    while pos < text.len() && left > 0 {
        let byte = text.as_bytes()[pos];
        let units = byte_units(byte);
        if units > left { break; }
        pos = (pos + char_width(byte)).min(text.len());
        left -= units;
    }
    return pos;
}

fn floor_range(text: &str, start: i64, end: i64) -> DocumentAnchor {
    let low = start.min(end).max(0) as u64;
    let high = start.max(end).max(0) as u64;
    let mut from = 0;
    let mut from_units = 0;
    let mut line = 1;
    while from < text.len() {
        let byte = text.as_bytes()[from];
        let units = byte_units(byte);
        if (from_units + units) as u64 > low { break; }
        if byte == 10 { line += 1; }
        from = (from + char_width(byte)).min(text.len());
        from_units += units;
    }
    let limit = high.min((from_units + comment_quote_max()) as u64);
    let mut to = from;
    let mut to_units = from_units;
    while to < text.len() {
        let byte = text.as_bytes()[to];
        let units = byte_units(byte);
        if (to_units + units) as u64 > limit { break; }
        to = (to + char_width(byte)).min(text.len());
        to_units += units;
    }
    let span = Anchor { from, to, prefix: before_context(text, from), suffix: after_context(text, to) };
    return DocumentAnchor { span, from_units, to_units, line };
}

fn js_space(text: &str, at: usize) -> bool {
    let b = text.as_bytes()[at];
    if b < 128 { return (b >= 9 && b <= 13) || b == 32; }
    if text.len() - at < 2 { return false; }
    let c = text.as_bytes()[at + 1];
    if b == 194 { return c == 160; }
    if text.len() - at < 3 { return false; }
    let d = text.as_bytes()[at + 2];
    return (b == 225 && c == 154 && d == 128)
        || (b == 226 && c == 128 && ((d >= 128 && d <= 138) || d == 168 || d == 169 || d == 175))
        || (b == 226 && c == 129 && d == 159)
        || (b == 227 && c == 128 && d == 128)
        || (b == 239 && c == 187 && d == 191);
}

fn has_quote(text: &str, from: usize, to: usize) -> bool {
    let mut i = from;
    while i < to {
        if !js_space(text, i) { return true; }
        i = (i + char_width(text.as_bytes()[i])).min(to);
    }
    return false;
}

pub fn message_anchor(text: &str, start: i64, end: i64) -> Option<Anchor> {
    let anchor = floor_range(text, start, end);
    if has_quote(text, anchor.span.from, anchor.span.to) { return Some(anchor.span); }
    return None;
}

pub fn document_anchor(text: &str, start: i64, end: i64) -> Option<DocumentAnchor> {
    let anchor = floor_range(text, start, end);
    if has_quote(text, anchor.span.from, anchor.span.to) { return Some(anchor); }
    return None;
}

fn bytes_equal(text: &str, from: usize, to: usize, other: &str) -> bool {
    if to - from != other.len() { return false; }
    let mut i = 0;
    while i < other.len() {
        if text.as_bytes()[from + i] != other.as_bytes()[i] { return false; }
        i += 1;
    }
    return true;
}

fn matches(text: &str, quote: &str, prefix: &str, suffix: &str, at: usize) -> bool {
    if quote.len() > text.len() - at { return false; }
    let to = at + quote.len();
    return bytes_equal(text, at, to, quote)
        && (bytes_equal(text, before_context(text, at), at, prefix)
            || bytes_equal(text, to, after_context(text, to), suffix));
}

pub fn find_message_anchor(text: &str, quote: &str, prefix: &str, suffix: &str) -> Option<Spot> {
    if quote.is_empty() { return None; }
    let mut at = 0;
    let mut units = 0;
    while at < text.len() {
        let byte = text.as_bytes()[at];
        if byte_units(byte) != 0 && matches(text, quote, prefix, suffix, at) {
            return Some(Spot { from: units, to: units + unit_count(quote) });
        }
        units += byte_units(byte);
        at += 1;
    }
    return None;
}

pub fn find_document_anchor(text: &str, quote: &str, prefix: &str, suffix: &str, anchor_from: i64) -> Option<Spot> {
    if quote.is_empty() { return None; }
    let mut at = 0;
    let mut units = 0;
    let mut best = None;
    let mut distance = u64::MAX;
    while at < text.len() {
        let byte = text.as_bytes()[at];
        if byte_units(byte) != 0 && matches(text, quote, prefix, suffix, at) {
            let gap = if anchor_from < 0 {
                units as u64 + anchor_from.unsigned_abs()
            } else {
                (units as u64).abs_diff(anchor_from as u64)
            };
            if gap < distance {
                best = Some(units);
                distance = gap;
            }
        }
        units += byte_units(byte);
        at += 1;
    }
    if let Some(from) = best {
        return Some(Spot { from, to: from + unit_count(quote) });
    }
    return None;
}
