// Pure planning operations from Lair b7af0679, workspace-index.ts.
fn next_delimiter(text: &[u8], mut at: usize, byte: u8) -> usize {
    while at < text.len() {
        if text[at] == byte { return at; }
        at += 1;
    }
    at
}

fn same_name(a: &[u8], start: usize, end: usize, b: &[u8], other: usize, stop: usize) -> bool {
    if other > stop || stop > b.len() || end - start != stop - other { return false; }
    let mut i = 0;
    while i < end - start {
        if a[start + i] != b[other + i] { return false; }
        i += 1;
    }
    true
}

fn seen(out: &[i64], pending: &[u8], add: &[u8], text: &[u8], start: usize, end: usize) -> bool {
    let mut at = 3;
    while at + 2 < out.len() {
        let other = out[at + 1] as usize;
        let stop = out[at + 2] as usize;
        let duplicate = if out[at] == 0 {
            same_name(text, start, end, pending, other, stop)
        } else {
            same_name(text, start, end, add, other, stop)
        };
        if duplicate {
            return true;
        }
        at += 3;
    }
    false
}

fn rebuild(hidden: i64) -> Vec<i64> {
    vec![1, hidden, 0]
}

fn merge_source(mut out: Vec<i64>, pending: &[u8], add: &[u8], text: &[u8], src: i64, hidden: i64) -> Vec<i64> {
    let mut start = 0;
    let mut count = out[2];
    while start < text.len() {
        let end = next_delimiter(text, start, b'\n');
        if end == text.len() { break; }
        if !seen(&out, pending, add, text, start, end) {
            if count + 1 > 500 { return rebuild(hidden); }
            out.extend([src, start as i64, end as i64]);
            count += 1;
        }
        start = end + 1;
    }
    out[2] = count;
    out
}

pub fn merge_events(pending: &str, pending_hidden: i64, pending_rebuild: i64, add: &str, add_null: i64, add_hidden: i64) -> Vec<i64> {
    if pending_rebuild != 0 { return rebuild(pending_hidden); }
    let hidden = pending_hidden + add_hidden;
    if add_null != 0 { return rebuild(hidden); }
    let (pending, add) = (pending.as_bytes(), add.as_bytes());
    let out = merge_source(vec![0, hidden, 0], pending, add, pending, 0, hidden);
    if out[0] != 0 { return out; }
    merge_source(out, pending, add, add, 1, hidden)
}

pub fn classify(listable: i64, parts_len: i64, kind: i64, skipped: i64, plain: i64, has_file: i64, has_dir: i64) -> i64 {
    if listable == 0 || parts_len == 0 { return 0; }
    if kind == 1 && skipped != 0 {
        let removed = if has_file != 0 { 16 } else { 0 };
        let tree = if has_dir != 0 { 8 } else { 0 };
        return 1 + removed + tree;
    }
    if kind == 2 && parts_len <= 13 && plain != 0 {
        let tree = if has_dir != 0 { 8 } else { 0 };
        let added = if has_file == 0 || has_dir != 0 { 32 } else { 0 };
        return 2 + tree + added;
    }
    if kind == 1 && parts_len <= 12 { return 3; }
    if kind == 1 { return if plain != 0 { 76 } else { 12 }; }
    if has_file != 0 { return 21; }
    if has_dir != 0 { return 13; }
    5
}

pub fn plain_needed(listable: i64, parts_len: i64, kind: i64, skipped: i64) -> i64 {
    if listable != 0 && parts_len > 0 && ((kind == 2 && parts_len <= 13) || (kind == 1 && skipped == 0 && parts_len > 12)) { return 1; }
    0
}

pub fn over_limit(visited: i64, limit: i64) -> i64 {
    if visited * 10 > limit * 9 { return 1; }
    0
}

pub fn usable(disposed: i64, truncated: i64, settled_over: i64) -> i64 {
    if disposed == 0 && truncated == 0 && settled_over == 0 { return 1; }
    0
}

fn prefix_match(keys: &[u8], start: usize, end: usize, relative: &[u8]) -> bool {
    let n = relative.len();
    if end - start < n || (end - start > n && keys[start + n] != b'/') { return false; }
    let mut i = 0;
    while i < n {
        if keys[start + i] != relative[i] { return false; }
        i += 1;
    }
    true
}

pub fn remove_tree_pick(keys: &str, relative: &str) -> Vec<i64> {
    let (keys, relative) = (keys.as_bytes(), relative.as_bytes());
    let mut out = vec![0, 0];
    let mut start = 0;
    let mut deleted = 0;
    while start < keys.len() {
        let end = next_delimiter(keys, start, b'\n');
        if end == keys.len() { break; }
        let flag = i64::from(prefix_match(keys, start, end, relative));
        out.push(flag);
        deleted += flag;
        start = end + 1;
    }
    out[0] = (out.len() - 2) as i64;
    out[1] = deleted;
    out
}

pub fn put_dirs(relative: &str) -> Vec<i64> {
    let text = relative.as_bytes();
    let mut out = vec![0];
    let mut at = next_delimiter(text, 0, b'/');
    while at > 0 && at < text.len() {
        out.push(at as i64);
        at = next_delimiter(text, at + 1, b'/');
    }
    out[0] = (out.len() - 1) as i64;
    out
}
