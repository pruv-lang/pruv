#[derive(Clone, Copy)]
pub struct Parsed { pub ok: bool, pub dot1: usize, pub dot2: usize }
struct Span { lo: usize, hi: usize }

pub fn sorted_items(kinds: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut code = 0;
    while code < 4 {
        let mut i = 0;
        while i < kinds.len() {
            if kinds[i] == code { out.push(i as i64); }
            i = i + 1;
        }
        code = code + 1;
    }
    return out;
}

fn trim_width(text: &str, i: usize) -> usize {
    let a = text.as_bytes()[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if i + 1 < text.len() && a == 194 && text.as_bytes()[i + 1] == 160 { return 2; }
    if i + 2 < text.len() {
        let b = text.as_bytes()[i + 1];
        let c = text.as_bytes()[i + 2];
        if (a == 225 && b == 154 && c == 128) ||
           (a == 226 && b == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175)) ||
           (a == 226 && b == 129 && c == 159) ||
           (a == 227 && b == 128 && c == 128) ||
           (a == 239 && b == 187 && c == 191) { return 3; }
    }
    return 0;
}

fn trim_span(text: &str) -> Span {
    let mut lo = 0;
    let mut hi = text.len();
    while lo < hi {
        let width = trim_width(text, lo);
        if width == 0 { break; }
        lo = lo + width;
    }
    while lo < hi {
        let mut start = hi - 1;
        while start > lo && !text.is_char_boundary(start) {
            start = start - 1;
        }
        if trim_width(text, start) == 0 { break; }
        hi = start;
    }
    return Span { lo, hi };
}

fn append_trimmed(mut out: String, text: &str) -> String {
    let span = trim_span(text);
    out.push_str(&text[span.lo..span.hi]);
    return out;
}

fn append_heading(mut out: String, name: &str) -> String {
    out.push_str(name);
    return out;
}

pub fn plain_text(version: &str, date: &str, kinds: &[i64], ko: &Vec<String>,
                  en: &Vec<String>, english: bool, names: &Vec<String>) -> String {
    assert!(kinds.len() == ko.len() && kinds.len() == en.len() && names.len() == 4);
    let mut out = String::new();
    // A larger joined string cannot be represented by the Pruv runtime.
    if out.len() + version.len() + 5 > 1099511627776 { return out; }
    out.push_str("Lair ");
    out.push_str(version);
    if date.len() != 0 {
        if out.len() + date.len() + 4 > 1099511627776 { return out; }
        out.push_str(" · ");
        out.push_str(date);
    }
    let mut code = 0;
    while code < 4 {
        let mut started = false;
        let mut i = 0;
        while i < kinds.len() {
            if kinds[i] == code as i64 {
                if !started {
                    let name = &names[code];
                    if out.len() + name.len() + 2 > 1099511627776 { return out; }
                    out.push_str("\n\n");
                    out = append_heading(out, name);
                    started = true;
                }
                let korean = &ko[i];
                let english_text = &en[i];
                let use_english = (english && english_text.len() != 0) || (!english && korean.len() == 0);
                let item_len = if use_english { english_text.len() } else { korean.len() };
                if out.len() + item_len + 3 > 1099511627776 { return out; }
                out.push_str("\n- ");
                if use_english {
                    out = append_trimmed(out, english_text);
                } else {
                    out = append_trimmed(out, korean);
                }
            }
            i = i + 1;
        }
        code = code + 1;
    }
    return out;
}

fn digit(byte: u8) -> bool {
    return 48 <= byte && byte <= 57;
}

pub fn parse_version(text: &str) -> Parsed {
    let mut i = 0;
    let mut dot1 = 0;
    let mut dot2 = 0;
    let mut part_start = 0;
    while i < text.len() {
        let byte = text.as_bytes()[i];
        if !digit(byte) {
            if byte != 46 || i == part_start || dot2 != 0 {
                return Parsed { ok: false, dot1: 0, dot2: 0 };
            }
            if dot1 == 0 { dot1 = i; }
            else { dot2 = i; }
            part_start = i + 1;
        }
        i = i + 1;
    }
    if dot2 == 0 || i == part_start {
        return Parsed { ok: false, dot1: 0, dot2: 0 };
    }
    return Parsed { ok: true, dot1, dot2 };
}

fn compare_part(a: &str, mut i: usize, end_a: usize, b: &str, mut j: usize, end_b: usize) -> i64 {
    while i < end_a && a.as_bytes()[i] == 48 { i = i + 1; }
    while j < end_b && b.as_bytes()[j] == 48 { j = j + 1; }
    if end_a - i < end_b - j { return -1; }
    if end_a - i > end_b - j { return 1; }
    while i < end_a {
        let x = a.as_bytes()[i];
        let y = b.as_bytes()[j];
        if x < y { return -1; }
        if x > y { return 1; }
        i = i + 1;
        j = j + 1;
    }
    return 0;
}

pub fn compare_versions(a: &str, b: &str) -> i64 {
    let y = parse_version(b);
    return compare_parsed(a, b, y);
}

fn compare_parsed(a: &str, b: &str, y: Parsed) -> i64 {
    let x = parse_version(a);
    if !x.ok || !y.ok { return 2; }
    let first = compare_part(a, 0, x.dot1, b, 0, y.dot1);
    if first != 0 { return first; }
    let second = compare_part(a, x.dot1 + 1, x.dot2, b, y.dot1 + 1, y.dot2);
    if second != 0 { return second; }
    return compare_part(a, x.dot2 + 1, a.len(), b, y.dot2 + 1, b.len());
}

fn keep_entry(entry: &str, host: bool, has_version: bool, version: &str, parsed: Parsed, current: bool) -> bool {
    if current && entry == version { return false; }
    return !host || !has_version || compare_parsed(entry, version, parsed) != 1;
}

pub fn history_plan(versions: &Vec<String>, host: bool, has_version: bool, version: &str,
                    has_current: bool, current_version: &str, has_latest: bool, latest_version: &str) -> Vec<i64> {
    let parsed = parse_version(version);
    let current = host && has_current && has_version && current_version == version;
    let mut latest = has_latest && !(current && current_version == latest_version);
    let mut i = 0;
    while latest && i < versions.len() {
        if versions[i] == latest_version &&
           keep_entry(&versions[i], host, has_version, version, parsed, current) {
            latest = false;
        }
        i = i + 1;
    }
    let mut out = Vec::new();
    if latest { out.push(-2); }
    if current { out.push(-1); }
    i = 0;
    while i < versions.len() {
        if keep_entry(&versions[i], host, has_version, version, parsed, current) {
            out.push(i as i64);
        }
        i = i + 1;
    }
    return out;
}

pub fn date_end(published_at: &str) -> i64 {
    if published_at.len() < 10 { return 0; }
    let mut i = 0;
    while i < 10 {
        let byte = published_at.as_bytes()[i];
        if i == 4 || i == 7 {
            if byte != 45 { return 0; }
        } else if !digit(byte) { return 0; }
        i = i + 1;
    }
    return 10;
}
