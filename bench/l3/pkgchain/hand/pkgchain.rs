pub fn chain_max() -> i64 { 20 }

fn byte(b: u8, folder: bool) -> u8 {
    if folder && b == b'\\' { b'/' } else { b.to_ascii_lowercase() }
}
fn suffix(text: &str, end: usize, folder: bool, piece: &str) -> bool {
    let bytes = text.as_bytes();
    let tail = piece.as_bytes();
    if end < tail.len() { return false; }
    let start = end - tail.len();
    if start > 0 && byte(bytes[start - 1], folder) != b'/' { return false; }
    let mut i = tail.len();
    while i > 0 {
        i -= 1;
        if byte(bytes[start + i], folder) != tail[i] { return false; }
    }
    true
}
fn source_roots(text: &str, end: usize, folder: bool) -> bool {
    suffix(text, end, folder, "src/main/java") || suffix(text, end, folder, "src/test/java")
        || suffix(text, end, folder, "src/main/kotlin") || suffix(text, end, folder, "src/test/kotlin")
        || suffix(text, end, folder, "src/main/scala") || suffix(text, end, folder, "src/test/scala")
}
pub fn is_source_root(folder: &str, path: &str) -> bool {
    if !path.is_empty() { return source_roots(path, path.len(), false); }
    let mut end = folder.len();
    while end > 0 && byte(folder.as_bytes()[end - 1], true) == b'/' { end -= 1; }
    source_roots(folder, end, true)
}
pub fn under_source_root(folder: &str, path: &str) -> bool {
    if is_source_root(folder, "") { return true; }
    let mut i = 1;
    while i < path.len() {
        if path.as_bytes()[i] == b'/' && source_roots(path, i, false) { return true; }
        i += 1;
    }
    false
}
pub fn touches(key: &str, base: &str) -> bool {
    if base.is_empty() { return true; }
    if key.len() < base.len() || (key.len() > base.len() && key.as_bytes()[base.len()] != b'/') {
        return false;
    }
    let mut i = 0;
    while i < base.len() {
        if key.as_bytes()[i] != base.as_bytes()[i] { return false; }
        i += 1;
    }
    true
}
pub fn changed_since(path: &str, born: i64, keys: &[String], seq: &[i64]) -> bool {
    let mut i = 0;
    while i < keys.len() {
        if seq[i] > 0 && seq[i] > born && touches(path, &keys[i]) { return true; }
        i += 1;
    }
    false
}
pub fn note_changed(paths: &[String], slots: &[i64], reads: &[String], reads_seq: &mut [i64],
                    changed: &mut [i64], change_seq: i64, mut read_seq: i64) -> i64 {
    let seq = change_seq + 1;
    let mut i = 0;
    while i < paths.len() {
        changed[slots[i] as usize] = seq;
        let mut j = 0;
        while j < reads.len() {
            if touches(&reads[j], &paths[i]) {
                read_seq += 1;
                reads_seq[j] = read_seq;
            }
            j += 1;
        }
        i += 1;
    }
    let mut live = 0;
    let mut k = 0;
    while k < changed.len() {
        if changed[k] > 0 { live += 1; }
        k += 1;
    }
    if live > 200 {
        let mut j = 0;
        while j < changed.len() {
            if changed[j] > 0 && changed[j] < seq - 100 { changed[j] = 0; }
            j += 1;
        }
    }
    read_seq
}
pub fn listing(child: i64, pre: i64) -> i64 {
    if child >= 0 { child } else { pre }
}
pub struct Tree {
    first: Vec<i64>, count: Vec<i64>, error: Vec<i64>, dropped: Vec<i64>,
    kind: Vec<i64>, skip: Vec<i64>, child: Vec<i64>, pre: Vec<i64>,
}
pub fn tree_new(first: &[i64], count: &[i64], error: &[i64], dropped: &[i64], kind: &[i64],
                skip: &[i64], child: &[i64], pre: &[i64]) -> Tree {
    Tree { first: first.to_vec(), count: count.to_vec(), error: error.to_vec(),
           dropped: dropped.to_vec(), kind: kind.to_vec(), skip: skip.to_vec(),
           child: child.to_vec(), pre: pre.to_vec() }
}
pub fn only_dir(folder: &str, path: &str, known: i64, rows: &Tree) -> i64 {
    let (first, count, error, dropped, kind, skip) =
        (&rows.first, &rows.count, &rows.error, &rows.dropped, &rows.kind, &rows.skip);
    if known < 0 { return -1; }
    let d = known as usize;
    if error[d] != 0 || dropped[d] != 0 || count[d] != 1 { return -1; }
    let entry = first[d];
    let i = entry as usize;
    if kind[i] != 0 || skip[i] != 0 || is_source_root(folder, path) || !under_source_root(folder, path) {
        return -1;
    }
    entry
}
pub fn chain_of(folder: &str, packages: bool, entry: i64, rows: &Tree, paths: &[String]) -> Vec<i64> {
    let (kind, child, pre) = (&rows.kind, &rows.child, &rows.pre);
    let mut chain = Vec::with_capacity(chain_max() as usize);
    chain.push(entry);
    if !packages || kind[entry as usize] != 0 { return chain; }
    let mut cur = entry;
    while chain.len() < chain_max() as usize {
        let i = cur as usize;
        let next = only_dir(folder, &paths[i], listing(child[i], pre[i]), rows);
        if next < 0 { break; }
        chain.push(next);
        cur = next;
    }
    chain
}
pub fn extended_chain(folder: &str, packages: bool, from: &str, known: i64, rows: &Tree,
                      paths: &[String]) -> Vec<i64> {
    let (child, pre) = (&rows.child, &rows.pre);
    let mut chain = Vec::with_capacity(chain_max() as usize);
    if !packages { return chain; }
    let mut cur = -1;
    let mut dir = known;
    while chain.len() < chain_max() as usize {
        let next = if cur < 0 {
            only_dir(folder, from, dir, rows)
        } else {
            only_dir(folder, &paths[cur as usize], dir, rows)
        };
        if next < 0 { break; }
        chain.push(next);
        let i = next as usize;
        cur = next;
        dir = listing(child[i], pre[i]);
    }
    chain
}
pub fn chain_end(folder: &str, packages: bool, from: &str, known: i64, rows: &Tree,
                 paths: &[String]) -> i64 {
    let chain = extended_chain(folder, packages, from, known, rows, paths);
    if chain.is_empty() { -1 } else { chain[chain.len() - 1] }
}
pub fn chain_label(chain: &[i64], names: &[String]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < chain.len() {
        if i > 0 { out.push_str("."); }
        out.push_str(&names[chain[i] as usize]);
        i += 1;
    }
    out
}
