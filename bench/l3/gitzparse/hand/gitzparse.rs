use std::collections::HashMap;

pub fn change_list() -> i64 { 2000 }

fn digit(b: u8) -> bool { b >= b'0' && b <= b'9' }
fn alnum(b: u8) -> bool {
    (b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z') || digit(b)
}

pub fn ref_part_keeps(value: &str) -> bool {
    let bytes = value.as_bytes();
    let n = bytes.len();
    if n == 0 || n > 201 { return false; }
    let suffix = *b".lock";
    let mut lock = n >= 5;
    let mut dot = false;
    let mut i = 0;
    while i < n {
        let b = bytes[i];
        if !alnum(b) && (i == 0 || (b != b'.' && b != b'_' && b != b'-')) {
            return false;
        }
        if dot && b == b'.' { return false; }
        if n >= 5 && i >= n - 5 && b != suffix[i - (n - 5)] { lock = false; }
        dot = b == b'.';
        i += 1;
    }
    !dot && !lock
}

pub fn names(bytes: &[u8]) -> Vec<i64> {
    let n = bytes.len();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < n {
        if bytes[i] == 0 {
            if start < i {
                out.push(start as i64);
                out.push(i as i64);
            }
            start = i + 1;
        }
        i += 1;
    }
    out
}

pub struct Status { pub spans: Vec<i64>, pub overflow: bool }

pub fn status_pairs(bytes: &[u8], cap: i64) -> Status {
    let n = bytes.len();
    let mut spans = Vec::new();
    let mut start = 0;
    let mut i = 0;
    let mut pending = false;
    let mut status_start = 0;
    let mut status_end = 0;
    while i <= n {
        if i == n || bytes[i] == 0 {
            if start < i {
                if pending {
                    if spans.len() as i64 / 4 == cap {
                        return Status { spans, overflow: true };
                    }
                    spans.push(status_start as i64);
                    spans.push(status_end as i64);
                    spans.push(start as i64);
                    spans.push(i as i64);
                } else {
                    status_start = start;
                    status_end = i;
                }
                pending = !pending;
            }
            start = i + 1;
        }
        i += 1;
    }
    Status { spans, overflow: false }
}

fn nul_end(bytes: &[u8], start: usize) -> usize {
    let n = bytes.len();
    let mut i = start;
    while i < n && bytes[i] != 0 { i += 1; }
    i
}

fn number(bytes: &[u8], start: usize, end: usize) -> (usize, i64) {
    let mut i = start;
    let mut value = 0;
    while i < end && digit(bytes[i]) {
        let d = i64::from(bytes[i] - b'0');
        if value > (i64::MAX - d) / 10 {
            value = i64::MAX;
        } else {
            value = value * 10 + d;
        }
        i += 1;
    }
    (i, value)
}

struct NumstatRow { added: i64, removed: i64, path: usize }

fn numstat_row(bytes: &[u8], start: usize, end: usize) -> Option<NumstatRow> {
    let (tab, added) = number(bytes, start, end);
    if tab == start || tab == end || bytes[tab] != b'\t' { return None; }
    let next = tab + 1;
    let (path_tab, removed) = number(bytes, next, end);
    if path_tab == next || path_tab + 1 >= end || bytes[path_tab] != b'\t' { return None; }
    Some(NumstatRow { added, removed, path: path_tab + 1 })
}

pub struct Numstat {
    pub added: Vec<i64>,
    pub removed: Vec<i64>,
    pub path_start: Vec<i64>,
    pub path_end: Vec<i64>,
}

pub fn numstat(text: &str) -> Numstat {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut slots: HashMap<&str, i64> = HashMap::new();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut path_start = Vec::new();
    let mut path_end = Vec::new();
    let mut start = 0;
    while start < n {
        let end = nul_end(bytes, start);
        match numstat_row(bytes, start, end) {
            Some(entry) => {
                let path_at = entry.path;
                if text.is_char_boundary(path_at) && text.is_char_boundary(end) {
                    let path = &text[path_at..end];
                    match slots.get(path).copied() {
                        Some(row) => {
                            if row >= 0 && row < added.len() as i64 {
                                added[row as usize] = entry.added;
                                removed[row as usize] = entry.removed;
                                path_start[row as usize] = path_at as i64;
                                path_end[row as usize] = end as i64;
                            }
                        }
                        None => {
                            slots.insert(path, added.len() as i64);
                            added.push(entry.added);
                            removed.push(entry.removed);
                            path_start.push(path_at as i64);
                            path_end.push(end as i64);
                        }
                    }
                }
            }
            None => {}
        }
        start = end + 1;
    }
    Numstat { added, removed, path_start, path_end }
}

fn hex_digit(b: u8) -> bool { digit(b) || (b >= b'a' && b <= b'f') }

struct TreeRow { kind: i64, lo: usize, hi: usize, size: i64, path: usize }

fn tree_row(bytes: &[u8], start: usize, end: usize, with_sizes: bool) -> Option<TreeRow> {
    let (mode_end, mode) = number(bytes, start, end);
    if mode_end == start || mode_end + 6 > end ||
        bytes[mode_end] != b' ' || bytes[mode_end + 1] != b'b' ||
        bytes[mode_end + 2] != b'l' || bytes[mode_end + 3] != b'o' ||
        bytes[mode_end + 4] != b'b' || bytes[mode_end + 5] != b' ' {
        return None;
    }
    let mut kind = 0;
    if mode_end - start == 6 {
        if mode == 120000 {
            kind = 2;
        } else if mode == 100755 {
            kind = 1;
        }
    }
    let oid_start = mode_end + 6;
    let mut oid_end = oid_start;
    while oid_end < end && hex_digit(bytes[oid_end]) { oid_end += 1; }
    if oid_end - oid_start < 40 || oid_end - oid_start > 64 { return None; }
    let mut tab = oid_end;
    let mut size = -1;
    if with_sizes {
        if tab == end || bytes[tab] != b' ' { return None; }
        while tab < end && bytes[tab] == b' ' { tab += 1; }
        if tab == end { return None; }
        if bytes[tab] == b'-' {
            tab += 1;
        } else {
            let (after_size, count) = number(bytes, tab, end);
            if after_size == tab { return None; }
            tab = after_size;
            size = count;
        }
    }
    if tab == end || bytes[tab] != b'\t' { return None; }
    Some(TreeRow { kind, lo: oid_start, hi: oid_end, size, path: tab + 1 })
}

pub struct Tree {
    pub kind: Vec<i64>,
    pub oid_start: Vec<i64>,
    pub oid_end: Vec<i64>,
    pub size: Vec<i64>,
    pub path_start: Vec<i64>,
    pub path_end: Vec<i64>,
}

pub fn tree(text: &str, with_sizes: bool) -> Tree {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut slots: HashMap<&str, i64> = HashMap::new();
    let mut kind = Vec::new();
    let mut oid_start = Vec::new();
    let mut oid_end = Vec::new();
    let mut size = Vec::new();
    let mut path_start = Vec::new();
    let mut path_end = Vec::new();
    let mut start = 0;
    while start < n {
        let end = nul_end(bytes, start);
        match tree_row(bytes, start, end, with_sizes) {
            Some(entry) => {
                let path_at = entry.path;
                if text.is_char_boundary(path_at) && text.is_char_boundary(end) {
                    let path = &text[path_at..end];
                    match slots.get(path).copied() {
                        Some(row) => {
                            if row >= 0 && row < kind.len() as i64 {
                                kind[row as usize] = entry.kind;
                                oid_start[row as usize] = entry.lo as i64;
                                oid_end[row as usize] = entry.hi as i64;
                                size[row as usize] = entry.size;
                                path_start[row as usize] = path_at as i64;
                                path_end[row as usize] = end as i64;
                            }
                        }
                        None => {
                            slots.insert(path, kind.len() as i64);
                            kind.push(entry.kind);
                            oid_start.push(entry.lo as i64);
                            oid_end.push(entry.hi as i64);
                            size.push(entry.size);
                            path_start.push(path_at as i64);
                            path_end.push(end as i64);
                        }
                    }
                }
            }
            None => {}
        }
        start = end + 1;
    }
    Tree { kind, oid_start, oid_end, size, path_start, path_end }
}
