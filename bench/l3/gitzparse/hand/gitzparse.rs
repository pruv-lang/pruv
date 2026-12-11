// LMAP-LJ / LMAP-ADV hand Rust: the Git -z parsers of Lair src/backend/checkpoints.ts @8bd72631. Same types and fns in
// the same order as root.pruv. The host decodes the whole Git output once (lossy UTF-8) and passes the text.
use std::collections::HashMap;

#[derive(Debug)]
pub struct Change { pub status: String, pub path: String }
#[derive(Debug)]
pub struct Changes { pub changes: Vec<Change>, pub overflow: bool }
#[derive(Debug)]
pub struct NumstatEntry { pub path: String, pub added: u64, pub removed: u64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind { File, Exec, Link }
#[derive(Debug)]
pub struct TreeEntry { pub path: String, pub kind: EntryKind, pub oid: String, pub size: Option<u64> }

pub fn change_list() -> usize { 2000 }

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

fn nul_end(bytes: &[u8], start: usize) -> usize {
    let n = bytes.len();
    let mut i = start;
    while i < n && bytes[i] != 0 { i += 1; }
    i
}

// The non-empty names that end in NUL; an unterminated tail is dropped.
pub fn names(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < n {
        if bytes[i] == 0 {
            if start < i && text.is_char_boundary(start) && text.is_char_boundary(i) {
                out.push(text[start..i].to_string());
            }
            start = i + 1;
        }
        i += 1;
    }
    out
}

// Status / path pairs over the non-empty NUL-separated parts (the tail counts); an odd last part is dropped.
pub fn status_pairs(text: &str, cap: Option<usize>) -> Changes {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut changes: Vec<Change> = Vec::new();
    let mut start = 0;
    let mut i = 0;
    let mut pending: Option<usize> = None;
    let mut status_end = 0;
    while i <= n {
        if i == n || bytes[i] == 0 {
            if start < i {
                match pending {
                    Some(status_start) => {
                        match cap {
                            Some(limit) => {
                                if changes.len() == limit {
                                    return Changes { changes, overflow: true };
                                }
                            }
                            None => {}
                        }
                        if text.is_char_boundary(status_start) && text.is_char_boundary(status_end)
                            && text.is_char_boundary(start) && text.is_char_boundary(i) {
                            changes.push(Change { status: text[status_start..status_end].to_string(), path: text[start..i].to_string() });
                        }
                        pending = None;
                    }
                    None => {
                        pending = Some(start);
                        status_end = i;
                    }
                }
            }
            start = i + 1;
        }
        i += 1;
    }
    Changes { changes, overflow: false }
}

struct Number { end: usize, value: u64 }

// The decimal digits at `start`, stopping at i64::MAX (README KD-1).
fn number(bytes: &[u8], start: usize, end: usize) -> Number {
    let mut i = start;
    let mut value = 0u64;
    while i < end && digit(bytes[i]) {
        let d = u64::from(bytes[i] - b'0');
        if value > (9223372036854775807 - d) / 10 {
            value = 9223372036854775807;
        } else {
            value = value * 10 + d;
        }
        i += 1;
    }
    Number { end: i, value }
}

struct NumstatRow { added: u64, removed: u64, path: usize }

fn numstat_row(bytes: &[u8], start: usize, end: usize) -> Option<NumstatRow> {
    let added = number(bytes, start, end);
    let tab = added.end;
    if tab == start || tab == end || bytes[tab] != b'\t' { return None; }
    let next = tab + 1;
    let removed = number(bytes, next, end);
    let path_tab = removed.end;
    if path_tab == next || path_tab + 1 >= end || bytes[path_tab] != b'\t' { return None; }
    Some(NumstatRow { added: added.value, removed: removed.value, path: path_tab + 1 })
}

// Map order: a repeated path keeps its first position and takes the last value.
pub fn numstat(text: &str) -> Vec<NumstatEntry> {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut slots: HashMap<&str, usize> = HashMap::new();
    let mut out: Vec<NumstatEntry> = Vec::new();
    let mut start = 0;
    while start < n {
        let end = nul_end(bytes, start);
        match numstat_row(bytes, start, end) {
            Some(row) => {
                let path_at = row.path;
                if text.is_char_boundary(path_at) && text.is_char_boundary(end) {
                    let path = &text[path_at..end];
                    match slots.get(path).copied() {
                        Some(at) => {
                            match out.get_mut(at) {
                                Some(slot) => {
                                    slot.added = row.added;
                                    slot.removed = row.removed;
                                }
                                None => {}
                            }
                        }
                        None => {
                            slots.insert(path, out.len());
                            out.push(NumstatEntry { path: path.to_string(), added: row.added, removed: row.removed });
                        }
                    }
                }
            }
            None => {}
        }
        start = end + 1;
    }
    out
}

fn hex_digit(b: u8) -> bool { digit(b) || (b >= b'a' && b <= b'f') }

struct TreeRow { kind: EntryKind, oid: usize, oid_end: usize, size: Option<u64>, path: usize }

fn tree_row(bytes: &[u8], start: usize, end: usize, with_sizes: bool) -> Option<TreeRow> {
    let mode = number(bytes, start, end);
    let mode_end = mode.end;
    if mode_end == start || mode_end + 6 > end ||
        bytes[mode_end] != b' ' || bytes[mode_end + 1] != b'b' ||
        bytes[mode_end + 2] != b'l' || bytes[mode_end + 3] != b'o' ||
        bytes[mode_end + 4] != b'b' || bytes[mode_end + 5] != b' ' {
        return None;
    }
    let mut kind = EntryKind::File;
    if mode_end - start == 6 {
        if mode.value == 120000 {
            kind = EntryKind::Link;
        } else if mode.value == 100755 {
            kind = EntryKind::Exec;
        }
    }
    let oid = mode_end + 6;
    let mut oid_end = oid;
    while oid_end < end && hex_digit(bytes[oid_end]) { oid_end += 1; }
    if oid_end - oid < 40 || oid_end - oid > 64 { return None; }
    let mut tab = oid_end;
    let mut size: Option<u64> = None;
    if with_sizes {
        if tab == end || bytes[tab] != b' ' { return None; }
        while tab < end && bytes[tab] == b' ' { tab += 1; }
        if tab == end { return None; }
        if bytes[tab] == b'-' {
            tab += 1;
        } else {
            let count = number(bytes, tab, end);
            if count.end == tab { return None; }
            tab = count.end;
            size = Some(count.value);
        }
    }
    if tab == end || bytes[tab] != b'\t' { return None; }
    Some(TreeRow { kind, oid, oid_end, size, path: tab + 1 })
}

pub fn tree(text: &str, with_sizes: bool) -> Vec<TreeEntry> {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut slots: HashMap<&str, usize> = HashMap::new();
    let mut out: Vec<TreeEntry> = Vec::new();
    let mut start = 0;
    while start < n {
        let end = nul_end(bytes, start);
        match tree_row(bytes, start, end, with_sizes) {
            Some(row) => {
                let path_at = row.path;
                if text.is_char_boundary(path_at) && text.is_char_boundary(end)
                    && text.is_char_boundary(row.oid) && text.is_char_boundary(row.oid_end) {
                    let path = &text[path_at..end];
                    let oid = &text[row.oid..row.oid_end];
                    match slots.get(path).copied() {
                        Some(at) => {
                            match out.get_mut(at) {
                                Some(slot) => {
                                    slot.kind = row.kind;
                                    slot.oid = oid.to_string();
                                    slot.size = row.size;
                                }
                                None => {}
                            }
                        }
                        None => {
                            slots.insert(path, out.len());
                            out.push(TreeEntry { path: path.to_string(), kind: row.kind, oid: oid.to_string(), size: row.size });
                        }
                    }
                }
            }
            None => {}
        }
        start = end + 1;
    }
    out
}
