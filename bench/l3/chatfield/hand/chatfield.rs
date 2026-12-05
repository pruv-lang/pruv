use std::collections::HashSet;

fn space(s: &str, i: usize) -> i64 {
    let bytes = s.as_bytes();
    let b = bytes[i];
    if b == 10 || b == 13 { return 2; }
    if b == 9 || b == 11 || b == 12 || b == 32 { return 1; }
    if i + 1 >= bytes.len() { return 0; }
    let c = bytes[i + 1];
    if b == 194 && c == 160 { return 1; }
    if i + 2 >= bytes.len() { return 0; }
    let d = bytes[i + 2];
    if b == 225 && c == 154 && d == 128 { return 1; }
    if b == 226 && c == 128 && ((128 <= d && d <= 138) || d == 168 || d == 169 || d == 175) { return 1; }
    if b == 226 && c == 129 && d == 159 { return 1; }
    if b == 227 && c == 128 && d == 128 { return 1; }
    if b == 239 && c == 187 && d == 191 { return 1; }
    0
}

fn next(s: &str, i: usize) -> usize {
    let mut j = i + 1;
    while j < s.len() && !s.is_char_boundary(j) { j += 1; }
    j
}

pub fn same_spans(
    a_start: &Vec<i64>, a_end: &Vec<i64>, a_n: &Vec<i64>, a_id: &Vec<String>, a_title: &Vec<String>,
    b_start: &Vec<i64>, b_end: &Vec<i64>, b_n: &Vec<i64>, b_id: &Vec<String>, b_title: &Vec<String>,
) -> bool {
    let size = a_start.len();
    if size != a_end.len() || size != a_n.len() || size != a_id.len() || size != a_title.len()
        || size != b_start.len() || size != b_end.len() || size != b_n.len()
        || size != b_id.len() || size != b_title.len() { return false; }
    let mut i = 0;
    while i < size {
        if a_start[i] != b_start[i] || a_end[i] != b_end[i] || a_id[i] != b_id[i]
            || a_title[i] != b_title[i] || a_n[i] != b_n[i] { return false; }
        i += 1;
    }
    true
}

pub fn pick_number(used: &Vec<i64>) -> i64 {
    let mut set = HashSet::new();
    let mut i = 0;
    while i < used.len() {
        set.insert(used[i]);
        i += 1;
    }
    let mut n = 1;
    while n <= used.len() as i64 {
        if !set.contains(&n) { return n; }
        n += 1;
    }
    n
}

pub fn visible_title(title: &str) -> String {
    let mut out = String::new();
    let mut run = 0;
    let mut nl = false;
    let mut i = 0;
    while i < title.len() {
        let j = next(title, i);
        let k = space(title, i);
        if k > 0 {
            if k == 2 { nl = true; }
        } else {
            if run < i {
                if nl { out.push_str(" "); }
                else { out.push_str(&title[run..i]); }
            }
            out.push_str(&title[i..j]);
            run = j;
            nl = false;
        }
        i = j;
    }
    if run < i {
        if nl { out.push_str(" "); }
        else { out.push_str(&title[run..i]); }
    }
    out
}

pub fn visible_numbers(
    kinds: &Vec<i64>, texts: &Vec<String>, ids: &Vec<String>, used: &Vec<i64>,
    known_n: &Vec<i64>, known_id: &Vec<String>, known_title: &Vec<String>,
) -> Vec<i64> {
    let mut out = Vec::new();
    if kinds.len() != texts.len() || kinds.len() != ids.len()
        || known_n.len() != known_id.len() || known_n.len() != known_title.len() { return out; }
    let mut taken = Vec::new();
    let mut i = 0;
    while i < used.len() {
        taken.push(used[i]);
        i += 1;
    }
    let mut j = 0;
    while j < known_n.len() {
        taken.push(known_n[j]);
        j += 1;
    }
    let mut from = 0;
    let mut p = 0;
    while p < kinds.len() {
        if kinds[p] == 1 {
            let title = visible_title(&texts[p]);
            let id = &ids[p];
            let mut k = from;
            while k < known_n.len() && !(known_id[k] == *id && known_title[k] == title) { k += 1; }
            if k < known_n.len() {
                from = k + 1;
                out.push(k as i64);
                out.push(known_n[k]);
            } else {
                let n = pick_number(&taken);
                taken.push(n);
                out.push(-1);
                out.push(n);
            }
        }
        p += 1;
    }
    out
}

pub fn visible_value(kinds: &Vec<i64>, texts: &Vec<String>, labels: &Vec<String>) -> String {
    let mut out = String::new();
    if kinds.len() != texts.len() { return out; }
    let mut r = 0;
    let mut i = 0;
    while i < kinds.len() {
        if kinds[i] == 1 {
            if r >= labels.len() { return String::new(); }
            let label = &labels[r];
            if out.len() + label.len() > 1usize << 40 { return String::new(); }
            out.push_str(label);
            r += 1;
        } else {
            let text = &texts[i];
            if out.len() + text.len() > 1usize << 40 { return String::new(); }
            out.push_str(text);
        }
        i += 1;
    }
    if r != labels.len() { return String::new(); }
    out
}

fn units(s: &str, start: usize, end: usize) -> i64 {
    let bytes = s.as_bytes();
    let mut count = 0;
    let mut i = start;
    while i < end {
        let b = bytes[i];
        if b >= 240 && i + 4 <= end {
            count += 2;
            i += 4;
        } else {
            if b < 128 || b >= 192 { count += 1; }
            i += 1;
        }
    }
    count
}

pub fn visible_spans(kinds: &Vec<i64>, texts: &Vec<String>, labels: &Vec<String>) -> Vec<i64> {
    let mut out = Vec::new();
    if kinds.len() != texts.len() { return out; }
    let mut pos = 0;
    let mut r = 0;
    let mut i = 0;
    while i < kinds.len() {
        if kinds[i] == 1 {
            if r >= labels.len() { return Vec::new(); }
            let label = &labels[r];
            let width = units(label, 0, label.len());
            out.push(pos);
            pos += width;
            out.push(pos);
            r += 1;
        } else {
            let text = &texts[i];
            pos += units(text, 0, text.len());
        }
        i += 1;
    }
    if r != labels.len() { return Vec::new(); }
    out
}

pub fn shift_plan(starts: &Vec<i64>, ends: &Vec<i64>, a: i64, b: i64, ins: i64) -> Vec<i64> {
    let mut out = Vec::new();
    let delta = ins - (b - a);
    let mut i = 0;
    while i < starts.len() {
        let start = starts[i];
        let end = ends[i];
        if end <= a {
            out.push(0);
            out.push(start);
            out.push(end);
        } else if start >= b && (delta <= 0 || (start <= i64::MAX - delta && end <= i64::MAX - delta)) {
            out.push(1);
            out.push(start + delta);
            out.push(end + delta);
        } else {
            out.push(2);
            out.push(start);
            out.push(end);
        }
        i += 1;
    }
    out
}

#[derive(Debug)]
pub struct Region { pub a: i64, pub b: i64, pub ins: i64 }

pub fn compare_region(prev: &str, value: &str) -> Region {
    let p = prev.as_bytes();
    let v = value.as_bytes();
    let n = if p.len() < v.len() { p.len() } else { v.len() };
    let mut h = 0;
    while h < n && p[h] == v[h] { h += 1; }
    while h > 0 && (!prev.is_char_boundary(h) || !value.is_char_boundary(h)) { h -= 1; }
    let prefix = units(prev, 0, h);
    let mut high = 0;
    if h + 4 <= n && p[h] >= 240 && p[h] == v[h] && p[h + 1] == v[h + 1]
        && p[h + 2] / 16 == v[h + 2] / 16 { high = 1; }
    let mut t = 0;
    while t < n - h && p[p.len() - 1 - t] == v[v.len() - 1 - t] { t += 1; }
    while t > 0 && !prev.is_char_boundary(p.len() - t) { t -= 1; }
    let pe = p.len() - t;
    let ve = v.len() - t;
    let suffix = units(prev, pe, p.len());
    let mut low = 0;
    if pe - h >= 4 && ve - h >= 4 && p[pe - 4] >= 240 && v[ve - 4] >= 240
        && p[pe - 2] % 16 == v[ve - 2] % 16 && p[pe - 1] == v[ve - 1] { low = 1; }
    let pm = units(prev, h, pe);
    let vm = units(value, h, ve);
    let inner = if pm < vm { pm } else { vm };
    let max = inner + suffix;
    // The shared high surrogate can overlap a whole character in the common suffix.
    if high > max { high = max; }
    let mut tail = suffix + low;
    if tail > max - high { tail = max - high; }
    let pu = prefix + pm + suffix;
    let vu = prefix + vm + suffix;
    Region { a: prefix + high, b: pu - tail, ins: vu - prefix - tail - high }
}
