use std::collections::HashMap;

pub fn kind_group(kind: i64, action: i64, has_title_key: bool) -> i64 {
    if kind == 0 { return 1; }
    if kind == 1 { return 5; }
    if kind == 2 { return 4; }
    if kind == 3 && !has_title_key { return 0; }
    if (kind == 4 || kind == 5) && 0 <= action && action <= 2 { return 0; }
    if kind == 4 { return 2; }
    3
}

pub fn kind_order(i: i64) -> i64 {
    if i < 0 || i >= 6 { return -1; }
    [1, 2, 0, 3, 4, 5][i as usize]
}

pub fn open_by_default(group: i64) -> bool { group == 1 }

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

fn absolute(s: &str, start: usize, end: usize) -> bool {
    if start == end { return false; }
    let bytes = s.as_bytes();
    let c = bytes[start];
    if c == b'/' { return true; }
    end - start >= 3
        && ((b'A' <= c && c <= b'Z') || (b'a' <= c && c <= b'z'))
        && bytes[start + 1] == b':'
        && (bytes[start + 2] == b'/' || bytes[start + 2] == b'\\')
}

#[derive(Clone, Copy)]
pub struct PathRange {
    pub code: i64,
    pub start: i64,
    pub end: i64,
}

pub fn activity_path(path: &str, title: &str) -> PathRange {
    if !path.is_empty() { return PathRange { code: 1, start: 0, end: 0 }; }
    let bytes = title.as_bytes();
    let mut start = 0;
    let mut end = bytes.len();
    while start < end {
        let width = space_at(title, start);
        if width == 0 { break; }
        start += width;
    }
    while end > start {
        let tail = space_before(title, end);
        if tail == 0 || tail > end - start { break; }
        end -= tail;
    }
    if absolute(title, start, end) {
        let mut i = start;
        while i < end {
            if (end - i >= 2 && bytes[i] == 44 && bytes[i + 1] == 32)
                || (end - i >= 5 && bytes[i] == 32 && bytes[i + 1] == 226
                    && bytes[i + 2] == 134 && bytes[i + 3] == 146 && bytes[i + 4] == 32)
            {
                return PathRange { code: 0, start: 0, end: 0 };
            }
            i += 1;
        }
        return PathRange { code: 2, start: start as i64, end: end as i64 };
    }
    PathRange { code: 0, start: 0, end: 0 }
}

pub fn file_row_key(path: &str) -> String {
    let mut out = String::with_capacity(6 + path.len());
    out.push_str("\0file\0");
    out.push_str(path);
    out
}

pub fn collect_file_rows(
    paths: &[String], titles: &[String], keys: &[String],
    has_stat: &[i64], added: &[i64], removed: &[i64],
) -> Vec<i64> {
    let n = paths.len();
    let mut out = Vec::new();
    if titles.len() != n || keys.len() != n || has_stat.len() != n
        || added.len() != n || removed.len() != n
    {
        return out;
    }
    let mut index: HashMap<&str, i64> = HashMap::new();
    let mut first = vec![0; n];
    let mut calls = vec![0; n];
    let mut last = vec![0; n];
    let mut counted = vec![false; n];
    let mut sum_added = vec![0; n];
    let mut sum_removed = vec![0; n];
    let mut rows = 0;
    let mut i = 0;
    while i < n {
        if activity_path(&paths[i], &titles[i]).code != 0 {
            let mut slot = rows;
            match index.get(keys[i].as_str()) {
                Some(&found) => slot = found as usize,
                None => {
                    index.insert(&keys[i], rows as i64);
                    first[slot] = i as i64;
                    counted[slot] = true;
                    rows += 1;
                }
            }
            calls[slot] += 1;
            last[slot] = i as i64;
            counted[slot] = counted[slot] && has_stat[i] != 0;
            if counted[slot] {
                sum_added[slot] += added[i];
                sum_removed[slot] += removed[i];
            } else {
                sum_added[slot] = 0;
                sum_removed[slot] = 0;
            }
        }
        i += 1;
    }

    out.reserve(7 * rows);
    let mut row = 0;
    while row < rows {
        let flag = i64::from(counted[row]);
        out.push(first[row]);
        out.push(calls[row]);
        out.push(last[row]);
        out.push(flag);
        out.push(flag);
        out.push(sum_added[row]);
        out.push(sum_removed[row]);
        row += 1;
    }
    out
}

pub fn mark_of(mark: i64, kind: i64, untracked: bool) -> i64 {
    if mark != 0 { return mark; }
    if kind == 0 { return 6; }
    if kind == 1 { return 4; }
    if kind == 2 && untracked { return 2; }
    if kind == 2 { return 3; }
    1
}

pub fn dir_mark_of(mark: i64) -> i64 {
    if mark == 4 { return 0; }
    if mark == 6 { return 3; }
    if mark == 1 { return 1; }
    2
}

pub fn rank(d: i64) -> i64 {
    if d < 0 || d >= 4 { return 0; }
    [0, 2, 1, 3][d as usize]
}

pub fn stronger_dir(a: i64, b: i64) -> i64 {
    if rank(b) > rank(a) { return b; }
    a
}
