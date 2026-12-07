// LMAP-RT: Lair c324aeda src/renderer/start-suggest.ts, the pure parts. Hand Rust shaped as the Pruv port (root.pruv), except the
// sort: hand uses `sort_by_key(Reverse)` on the index Vec, Pruv a stable insertion (no sort_by yet: GAPS row, MAIN-RI1 / GAPFIX-5).
// Bytes are u8, positions usize, never widened to i64 (LMAPHE-S1). Lowercase is ASCII (KD, LMAPRB-P2).

use std::cmp::Reverse;

const TEXT_LIMIT: usize = 1_073_741_824;

fn is_sep(b: u8) -> bool { b == b'/' || b == b'\\' }

fn is_windows(path: &str) -> bool {
    let p = path.as_bytes();
    if p.len() < 2 { return false; }
    let a = p[0];
    let b = p[1];
    (a.is_ascii_alphabetic() && b == b':') || (a == b'\\' && b == b'\\') || (a == b'/' && b == b'/')
}

fn copy_of(s: &str) -> String { s.to_string() }

/// baseName 55: the last non-empty part split on / or \ ; the whole path when there is none.
pub fn base_name(path: &str) -> String {
    let p = path.as_bytes();
    let mut end = p.len();
    while end > 0 && is_sep(p[end - 1]) { end -= 1; }
    if end == 0 { return copy_of(path); }
    let mut start = end;
    while start > 0 && !is_sep(p[start - 1]) { start -= 1; }
    if path.is_char_boundary(start) && path.is_char_boundary(end) { return copy_of(&path[start..end]); }
    copy_of(path)
}

fn push_text(mut out: String, s: &str) -> String {
    if s.len() < TEXT_LIMIT && out.len() + s.len() < TEXT_LIMIT { out.push_str(s); }
    out
}

fn push_ascii(mut out: String, c: u8) -> String {
    if out.len() + 4 < TEXT_LIMIT { out.push(c as char); }
    out
}

/// norm 62: drive / UNC paths: backslash to slash, trailing slashes off (the whole text when that empties it), ASCII lowercase;
/// other paths: trailing slashes off only (the whole text when that empties it).
pub fn norm_key(path: &str) -> String {
    let p = path.as_bytes();
    let win = is_windows(path);
    let mut end = p.len();
    while end > 0 && (p[end - 1] == b'/' || (win && p[end - 1] == b'\\')) { end -= 1; }
    if end == 0 { end = p.len(); }
    if !win {
        if path.is_char_boundary(end) { return copy_of(&path[..end]); }
        return copy_of(path);
    }
    let mut out = String::with_capacity(end);
    let mut run: usize = 0;
    let mut i: usize = 0;
    while i < end {
        let b = p[i];
        if b == b'\\' || b.is_ascii_uppercase() {
            if i > run && path.is_char_boundary(run) && path.is_char_boundary(i) { out = push_text(out, &path[run..i]); }
            if b == b'\\' { out = push_ascii(out, b'/'); } else { out = push_ascii(out, b + 32); }
            run = i + 1;
        }
        i += 1;
    }
    if end > run && path.is_char_boundary(run) && path.is_char_boundary(end) { out = push_text(out, &path[run..end]); }
    out
}

/// stamp: Date.parse ms; None (no date / bad date) is -Infinity and sorts last.
pub struct SuggestRow { pub folder: String, pub stamp: Option<i64> }
/// the kept item's index into rows ++ folders
pub struct Kept { pub index: u32 }

fn listed(names: &Vec<String>, name: &str) -> bool {
    let mut i: usize = 0;
    while i < names.len() {
        if names[i] == name { return true; }
        i += 1;
    }
    false
}

fn stamp_at(rows: &Vec<SuggestRow>, at: usize) -> Option<i64> {
    if at < rows.len() { return rows[at].stamp; }
    None
}

/// setSuggestions 76: dedup by norm key (rows first, then folders), newest first (stable), cut to max.
pub fn merge_suggestions(rows: &Vec<SuggestRow>, folders: &Vec<String>, max: u32) -> Vec<Kept> {
    assert!(rows.len() <= 100_000 && folders.len() <= 100_000);
    let mut keys: Vec<String> = Vec::new();
    let mut order: Vec<usize> = Vec::new();
    let mut i: usize = 0;
    while i < rows.len() {
        let key = norm_key(&rows[i].folder);
        if !listed(&keys, &key) {
            keys.push(key);
            order.push(i);
        }
        i += 1;
    }
    let mut f: usize = 0;
    while f < folders.len() {
        let key = norm_key(&folders[f]);
        if !listed(&keys, &key) {
            keys.push(key);
            order.push(rows.len() + f);
        }
        f += 1;
    }
    order.sort_by_key(|&k| Reverse(stamp_at(rows, k)));
    let mut out: Vec<Kept> = Vec::new();
    let mut k: usize = 0;
    while k < order.len() && k < max as usize {
        out.push(Kept { index: order[k] as u32 });
        k += 1;
    }
    out
}

/// entries 98: the folders whose norm key is not the norm key of a registered project path or the workspace path.
pub fn visible_rows(folders: &Vec<String>, registered: &Vec<String>) -> Vec<Kept> {
    assert!(folders.len() <= 100_000 && registered.len() <= 100_000);
    let mut skip: Vec<String> = Vec::new();
    let mut r: usize = 0;
    while r < registered.len() {
        skip.push(norm_key(&registered[r]));
        r += 1;
    }
    let mut out: Vec<Kept> = Vec::new();
    let mut i: usize = 0;
    while i < folders.len() {
        let key = norm_key(&folders[i]);
        if !listed(&skip, &key) { out.push(Kept { index: i as u32 }); }
        i += 1;
    }
    out
}

pub struct KeyRow { pub key: String, pub on: bool, pub error: bool }

/// suggestKey 110: `key:on:error` pieces joined with commas (the language prefix and the empty-list case stay with the host).
pub fn suggest_key(rows: &Vec<KeyRow>) -> String {
    assert!(rows.len() <= 100_000);
    let mut out = String::new();
    let mut i: usize = 0;
    while i < rows.len() {
        if i > 0 { out = push_text(out, ","); }
        out = push_text(out, &rows[i].key);
        if rows[i].on { out = push_text(out, ":1:"); } else { out = push_text(out, ":0:"); }
        if rows[i].error { out = push_text(out, "x"); }
        i += 1;
    }
    out
}
