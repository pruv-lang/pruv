// Byte scanner for Lair 83dad069e, src/shared/evidence.ts.
use std::{collections::HashSet, fmt::Write};

#[derive(Clone, Copy)]
pub struct CiteRef {
    pub s: i64,
    pub c: i64,
}
#[derive(Clone, Copy)]
pub struct CiteMatch {
    pub s: i64,
    pub c: i64,
    pub start: usize,
    pub end: usize,
}
#[derive(Clone, Copy)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}
#[derive(Clone, Copy)]
struct Number {
    value: i64,
    end: usize,
}
#[derive(Clone, Copy)]
struct Pair {
    s: i64,
    c: i64,
    end: usize,
}
#[derive(Clone, Copy)]
struct Cursor {
    byte: usize,
    units: usize,
}

fn space_at(t: &str, k: usize) -> usize {
    let n = t.len();
    let c = t.as_bytes()[k];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && k + 1 < n && t.as_bytes()[k + 1] == 160 {
        return 2;
    }
    if k + 2 < n {
        let (d, e) = (t.as_bytes()[k + 1], t.as_bytes()[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226
                && d == 128
                && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

fn trim_start(t: &str, mut a: usize, b: usize) -> usize {
    while a < b {
        let n = space_at(t, a);
        if n == 0 || a + n > b {
            break;
        }
        a += n;
    }
    a
}

fn digits(t: &str, at: usize) -> Number {
    let mut i = at;
    let mut value = 0;
    while i < t.len() && i - at < 6 {
        let c = t.as_bytes()[i] as i64;
        if !(48..=57).contains(&c) {
            break;
        }
        value = value * 10 + (c - 48);
        i += 1;
    }
    Number { value, end: i }
}

fn pair_at(t: &str, at: usize) -> Option<Pair> {
    if at == t.len() || t.as_bytes()[at] != b'S' {
        return None;
    }
    let s = digits(t, at + 1);
    if s.end == at + 1 || s.end == t.len() || t.as_bytes()[s.end] != b'-' {
        return None;
    }
    let c = digits(t, s.end + 1);
    if c.end == s.end + 1 {
        return None;
    }
    Some(Pair {
        s: s.value,
        c: c.value,
        end: c.end,
    })
}

pub fn parse_cite_key(t: &str) -> Option<CiteRef> {
    let p = pair_at(t, trim_start(t, 0, t.len()))?;
    if p.s == 0 || p.c == 0 || trim_start(t, p.end, t.len()) != t.len() {
        return None;
    }
    Some(CiteRef { s: p.s, c: p.c })
}

pub fn cite_key(r: CiteRef) -> String {
    let mut out = String::with_capacity(16);
    write!(out, "S{}-{}", r.s, r.c).unwrap();
    out
}

fn run_end(t: &str, at: usize) -> usize {
    let mut i = at + 1;
    while i < t.len() && t.as_bytes()[i] == t.as_bytes()[at] {
        i += 1;
    }
    i
}

fn fences(t: &str) -> Vec<Span> {
    let mut ranges = Vec::new();
    let mut start = 0;
    let mut width = 0;
    let mut mark = 0;
    let mut line = 0;
    let b = t.as_bytes();
    while line < t.len() {
        let mut end = line;
        while end < t.len() && b[end] != b'\n' {
            end += 1;
        }
        let mut i = line;
        while i < end && i - line < 3 && b[i] == b' ' {
            i += 1;
        }
        if i < end && (b[i] == 96 || b[i] == 126) {
            let j = run_end(t, i);
            if width == 0 {
                if j - i >= 3 {
                    start = line;
                    width = j - i;
                    mark = b[i];
                }
            } else if mark == b[i] && j - i >= width && j <= end && trim_start(t, j, end) == end {
                ranges.push(Span { start, end });
                width = 0;
            }
        }
        line = end + 1;
    }
    if width != 0 {
        ranges.push(Span {
            start,
            end: t.len(),
        });
    }
    ranges
}

fn find_close(t: &str, from: usize, width: usize) -> Option<usize> {
    let mut i = from;
    while i < t.len() {
        if t.as_bytes()[i] != 96 {
            i += 1;
            continue;
        }
        let end = run_end(t, i);
        if end - i == width {
            return Some(end);
        }
        i = end;
    }
    None
}

// Advance through one sorted run, never discarding a span that can still overlap.
fn advance(ranges: &[Span], from: usize, limit: usize, at: usize) -> usize {
    let mut i = from;
    while i < limit && ranges[i].end <= at {
        i += 1;
    }
    i
}

fn inline_code(t: &str, ranges: &mut Vec<Span>) {
    let count = ranges.len();
    let mut f = 0;
    let mut i = 0;
    while i < t.len() {
        if t.as_bytes()[i] != 96 {
            i += 1;
            continue;
        }
        f = advance(ranges, f, count, i);
        let j = run_end(t, i);
        if f < count && ranges[f].start <= i {
            i = j;
            continue;
        }
        if let Some(end) = find_close(t, j, j - i) {
            ranges.push(Span { start: i, end });
            i = end;
        } else {
            i = j;
        }
    }
}

// All '[' before the same ']' have the same chance of matching.
fn links(t: &str, ranges: &mut Vec<Span>, fences_count: usize) {
    let count = ranges.len();
    let mut f = 0;
    let mut code = fences_count;
    let mut i = 0;
    let b = t.as_bytes();
    while i < t.len() {
        if b[i] != b'[' {
            i += 1;
            continue;
        }
        let start = if i > 0 && b[i - 1] == b'!' { i - 1 } else { i };
        i += 1;
        while i < t.len() && b[i] != b']' && b[i] != b'\n' {
            i += 1;
        }
        if i + 1 >= t.len() || b[i] != b']' || b[i + 1] != b'(' {
            continue;
        }
        i += 2;
        while i < t.len() && b[i] != b')' && b[i] != b'\n' {
            i += 1;
        }
        if i == t.len() || b[i] != b')' {
            continue;
        }
        i += 1;
        f = advance(ranges, f, fences_count, start);
        code = advance(ranges, code, count, start);
        if (f == fences_count || ranges[f].start > start)
            && (code == count || ranges[code].start > start)
        {
            ranges.push(Span { start, end: i });
        }
    }
}

fn byte_ranges(t: &str) -> Vec<Span> {
    let mut ranges = fences(t);
    let count = ranges.len();
    inline_code(t, &mut ranges);
    links(t, &mut ranges, count);
    ranges.sort_by(|a, b| a.start.cmp(&b.start));
    ranges
}

fn position(t: &str, prev: Cursor, at: usize) -> Cursor {
    let Some(segment) = t.get(prev.byte..at) else {
        return Cursor { byte: 0, units: 0 };
    };
    let units = prev.units + segment.encode_utf16().count();
    Cursor { byte: at, units }
}

pub fn excluded_ranges(t: &str) -> Vec<Span> {
    let mut ranges = byte_ranges(t);
    let mut cursor = Cursor { byte: 0, units: 0 };
    for i in 0..ranges.len() {
        let span = ranges[i];
        cursor = position(t, cursor, span.start);
        let end = position(t, cursor, span.end);
        ranges[i] = Span {
            start: cursor.units,
            end: end.units,
        };
    }
    ranges
}

fn group_end(t: &str, at: usize) -> Option<usize> {
    let mut i = at + 1;
    while i < t.len() {
        let p = pair_at(t, trim_start(t, i, t.len()))?;
        let j = trim_start(t, p.end, t.len());
        if j == t.len() {
            return None;
        }
        if t.as_bytes()[j] == b']' {
            return Some(j + 1);
        }
        if t.as_bytes()[j] != b',' {
            return None;
        }
        i = j + 1;
    }
    None
}

pub fn find_citations(t: &str) -> Vec<CiteMatch> {
    let mut hits = Vec::new();
    if !t.contains('[') {
        return hits;
    }
    let skip = byte_ranges(t);
    let mut r = 0;
    let mut cursor = Cursor { byte: 0, units: 0 };
    let mut i = 0;
    while i < t.len() {
        if t.as_bytes()[i] != b'[' {
            i += 1;
            continue;
        }
        let Some(end) = group_end(t, i) else {
            i += 1;
            continue;
        };
        r = advance(&skip, r, skip.len(), i);
        if r == skip.len() || skip[r].start >= end {
            let start = position(t, cursor, i);
            cursor = position(t, start, end);
            let mut k = i + 1;
            while k < end {
                if let Some(p) = pair_at(t, k) {
                    if p.s > 0 && p.c > 0 {
                        hits.push(CiteMatch {
                            s: p.s,
                            c: p.c,
                            start: start.units,
                            end: cursor.units,
                        });
                    }
                    k = p.end;
                } else {
                    k += 1;
                }
            }
        }
        i = end;
    }
    hits
}

pub fn unique_citations(t: &str) -> Vec<CiteRef> {
    let hits = find_citations(t);
    let mut seen = HashSet::new();
    let mut list = Vec::new();
    for &hit in &hits {
        if seen.insert(hit.s * 1_000_000 + hit.c) {
            list.push(CiteRef { s: hit.s, c: hit.c });
        }
    }
    list
}
