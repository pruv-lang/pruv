fn space_len(b: &[u8], k: usize) -> usize {
    let n = b.len();
    let c = b[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && k + 1 < n && b[k + 1] == 160 {
        return 2;
    }
    if k + 2 >= n {
        return 0;
    }
    let c1 = b[k + 1];
    let c2 = b[k + 2];
    if c == 225 && c1 == 154 && c2 == 128 {
        return 3;
    }
    if c == 226 && c1 == 128 && (c2 <= 138 || c2 == 168 || c2 == 169 || c2 == 175) && c2 >= 128 {
        return 3;
    }
    if c == 226 && c1 == 129 && c2 == 159 {
        return 3;
    }
    if c == 227 && c1 == 128 && c2 == 128 {
        return 3;
    }
    if c == 239 && c1 == 187 && c2 == 191 {
        return 3;
    }
    return 0;
}

struct Span { start: usize, end: usize }

fn trim(b: &[u8], mut start: usize, mut end: usize) -> Span {
    while start < end {
        let width = space_len(b, start);
        if width == 0 || width > end - start { break; }
        start = start + width;
    }
    while start < end {
        if space_len(b, end - 1) == 1 {
            end = end - 1;
        } else if end - start >= 2 && space_len(b, end - 2) == 2 {
            end = end - 2;
        } else if end - start >= 3 && space_len(b, end - 3) == 3 {
            end = end - 3;
        } else { break; }
    }
    return Span { start: start, end: end };
}

fn bytes_equal(a: &[u8], start: usize, end: usize, b: &[u8], other: usize, last: usize) -> bool {
    if end - start != last - other { return false; }
    let mut i = 0;
    while i < end - start {
        if a[start + i] != b[other + i] { return false; }
        i = i + 1;
    }
    return true;
}

fn profile(b: &[u8], start: usize, end: usize) -> bool {
    if end - start < 8 || !bytes_equal(b, start, start + 7, "Profile".as_bytes(), 0, 7) {
        return false;
    }
    let mut i = start + 7;
    while i < end {
        if b[i] < 48 || b[i] > 57 { return false; }
        i = i + 1;
    }
    return true;
}

fn flush(mut out: Vec<i64>, size: i64, value: &Span, name: &Span, relative: i64) -> Vec<i64> {
    if value.start < value.end {
        out.push(value.start as i64);
        out.push(value.end as i64);
        if size == 5 {
            if name.start < name.end {
                out.push(name.start as i64);
                out.push(name.end as i64);
            } else {
                out.push(value.start as i64);
                out.push(value.end as i64);
            }
            out.push(relative);
        }
    }
    return out;
}

fn rank_of(b: &[u8], start: usize, end: usize, defaults: &Vec<i64>) -> i64 {
    let mut i = 0;
    while i < defaults.len() / 2 {
        let first = defaults[2 * i] as usize;
        let last = defaults[2 * i + 1] as usize;
        if bytes_equal(b, start, end, b, first, last) { return i as i64; }
        i = i + 1;
    }
    return i as i64;
}


pub fn firefox_profiles(text: &str) -> Vec<i64> {
    let b = text.as_bytes();
    let mut entries = Vec::new();
    let mut defaults = Vec::new();
    let mut kind = 0;
    let mut path = Span { start: 0, end: 0 };
    let mut name = Span { start: 0, end: 0 };
    let mut relative = Span { start: 0, end: 0 };
    let mut default = Span { start: 0, end: 0 };
    let mut start = 0;
    let mut end = 0;
    while end <= b.len() {
        if end == b.len() || b[end] == 10 {
            let line = trim(b, start, end);
            if line.start < line.end && b[line.start] != 59 && b[line.start] != 35 {
                if line.end - line.start >= 2 && b[line.start] == 91 && b[line.end - 1] == 93 {
                    if kind == 1 {
                        let flag = if bytes_equal(b, relative.start, relative.end, "0".as_bytes(), 0, 1) { 0 } else { 1 };
                        entries = flush(entries, 5, &path, &name, flag);
                    } else if kind == 2 {
                        defaults = flush(defaults, 2, &default, &name, 0);
                    }
                    kind = 0;
                    let first = line.start + 1;
                    let last = line.end - 1;
                    if profile(b, first, last) {
                        kind = 1;
                    } else if last - first >= 7 && bytes_equal(b, first, first + 7, "Install".as_bytes(), 0, 7) {
                        kind = 2;
                    }
                    path = Span { start: 0, end: 0 };
                    name = Span { start: 0, end: 0 };
                    relative = Span { start: 0, end: 0 };
                    default = Span { start: 0, end: 0 };
                } else if kind != 0 {
                    let mut eq = line.start;
                    while eq < line.end && b[eq] != 61 {
                        eq = eq + 1;
                    }
                    if eq > line.start && eq < line.end {
                        let key = trim(b, line.start, eq);
                        let value = trim(b, eq + 1, line.end);
                        if kind == 1 {
                            if bytes_equal(b, key.start, key.end, "Path".as_bytes(), 0, 4) {
                                path = value;
                            } else if bytes_equal(b, key.start, key.end, "Name".as_bytes(), 0, 4) {
                                name = value;
                            } else if bytes_equal(b, key.start, key.end, "IsRelative".as_bytes(), 0, 10) {
                                relative = value;
                            }
                        } else if bytes_equal(b, key.start, key.end, "Default".as_bytes(), 0, 7) {
                            default = value;
                        }
                    }
                }
            }
            if end == b.len() { break; }
            start = end + 1;
        }
        end = end + 1;
    }
    if kind == 1 {
        let flag = if bytes_equal(b, relative.start, relative.end, "0".as_bytes(), 0, 1) { 0 } else { 1 };
        entries = flush(entries, 5, &path, &name, flag);
    } else if kind == 2 {
        defaults = flush(defaults, 2, &default, &name, 0);
    }
    let count = entries.len() / 5;
    let mut ranks = Vec::with_capacity(count);
    let mut i = 0;
    while i < count {
        let at = 5 * i;
        ranks.push(rank_of(b, entries[at] as usize, entries[at + 1] as usize, &defaults));
        i = i + 1;
    }
    let mut out = Vec::with_capacity(entries.len());
    let mut r = 0;
    while r <= defaults.len() / 2 {
        i = 0;
        while i < count {
            if ranks[i] == r as i64 {
                out.push(entries[5 * i + 0]);
                out.push(entries[5 * i + 1]);
                out.push(entries[5 * i + 2]);
                out.push(entries[5 * i + 3]);
                out.push(entries[5 * i + 4]);
            }
            i = i + 1;
        }
        r = r + 1;
    }
    return out;
}
