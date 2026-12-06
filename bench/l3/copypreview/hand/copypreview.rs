use std::collections::{HashMap, HashSet};

pub struct Counts {
    pub included: i64,
    pub bytes: i64,
    pub excluded: i64,
}

pub struct Manifest {
    include: Vec<i64>,
    sizes: Vec<i64>,
}

pub fn manifest_new(include: &[i64], sizes: &[i64]) -> Manifest {
    Manifest { include: include.to_vec(), sizes: sizes.to_vec() }
}

pub fn manifest_counts(rows: &Manifest) -> Counts {
    let (include, sizes) = (&rows.include, &rows.sizes);
    let (mut included, mut bytes, mut excluded) = (0, 0, 0);
    for i in 0..include.len() {
        if include[i] != 0 {
            included += 1;
            bytes += sizes[i];
        } else {
            excluded += 1;
        }
    }
    Counts { included, bytes, excluded }
}

pub fn parent_code(path: &str, parents: &[i64]) -> i64 {
    let mut parent = 0;
    for &byte in path.as_bytes() {
        if byte == b'/' {
            if parent == parents.len() { return 1; }
            let kind = parents[parent];
            if kind == 0 { return 1; }
            if kind == 2 { return 2; }
            if kind != 1 { return 3; }
            parent += 1;
        }
    }
    0
}

pub fn original_code(parent: i64, new_file: bool, kind: i64, equal: bool) -> i64 {
    if parent == 2 { return 1; }
    if parent == 3 { return 2; }
    let missing = parent == 1 || kind == 0;
    if new_file { return if missing { 0 } else { 3 }; }
    if missing { return 4; }
    if kind == 2 { return 5; }
    if kind == 1 { return 6; }
    if !equal { return 7; }
    0
}

pub fn excluded_above(path: &str, text: &str, ends: &[i64], include: &[i64]) -> i64 {
    let mut known: HashMap<&str, i64> = HashMap::new();
    let mut start = 0;
    for (i, &end) in ends.iter().enumerate() {
        let end = end as usize;
        known.insert(&text[start..end], i as i64);
        start = end;
    }
    for (i, &byte) in path.as_bytes().iter().enumerate() {
        if byte == b'/' {
            let prefix = &path[..i];
            if let Some(&found) = known.get(prefix) {
                if found >= 0 && (found as usize) < include.len() && include[found as usize] == 0 {
                    return found;
                }
            }
        }
    }
    -1
}

pub fn apply_code(include: bool, dir: bool, entry: i64, above: bool,
                  read_ok: bool, equal: bool, original_ok: bool) -> i64 {
    if !include {
        if dir || entry == 1 { return 0; }
        return if entry == 0 { 1 } else { 2 };
    }
    if entry == 1 { return 3; }
    if entry == 0 && above { return 4; }
    if !read_ok { return 5; }
    if entry != 0 && equal { return 0; }
    if original_ok { return if entry == 0 { 6 } else { 7 }; }
    if entry == 0 { 8 } else { 9 }
}

pub struct Actions {
    pub write: i64,
    pub conflicts: i64,
}

pub fn apply_counts(codes: &[i64]) -> Actions {
    let (mut write, mut conflicts) = (0, 0);
    for &code in codes {
        if code == 6 || code == 7 { write += 1; }
        if code == 8 || code == 9 { conflicts += 1; }
    }
    Actions { write, conflicts }
}

fn skip_segment(segment: &str) -> bool {
    segment == ".git" || segment == "node_modules" || segment == ".venv"
        || segment == "dist" || segment == "build" || segment == ".lair-worktrees"
}

pub fn in_skip_dir(path: &str) -> bool {
    let mut start = 0;
    for (i, &byte) in path.as_bytes().iter().enumerate() {
        if byte == b'/' {
            if skip_segment(&path[start..i]) { return true; }
            start = i + 1;
        }
    }
    skip_segment(&path[start..])
}

pub fn clean_code(kind: i64, included: bool, rule_dir: bool, size_eq: bool, sha_eq: bool) -> i64 {
    if kind == 0 { return 0; }
    if kind != 1 && kind != 3 { return 1; }
    if kind == 1 { return 2; }
    if !included { return if rule_dir { 3 } else { 4 }; }
    if size_eq && sha_eq { return 0; }
    5
}

pub fn lose_name(count: i64) -> bool {
    count < 10
}

pub fn deleted_list(paths: &[String], include: &[i64], scan: &[String]) -> Vec<i64> {
    let mut present: HashSet<&str> = HashSet::new();
    for key in scan {
        present.insert(key);
    }
    let mut out = Vec::new();
    for i in 0..paths.len() {
        if include[i] != 0 && !present.contains(paths[i].as_str()) {
            out.push(i as i64);
            let mut pos = out.len() - 1;
            while pos > 0 {
                let prev = out[pos - 1];
                if paths[prev as usize] <= paths[i] { break; }
                out[pos] = prev;
                pos -= 1;
            }
            out[pos] = i as i64;
        }
    }
    out
}
