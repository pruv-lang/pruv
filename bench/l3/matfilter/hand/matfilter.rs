// LMAP-CD hand Rust: Lair cabeafa5 src/shared/file-types.ts (whole file: KIND_BY_EXT, fileExt, fileKind,
// normalizeQuery, matchesFileName), written first. Text is UTF-8 and is scanned as bytes; every table entry is ASCII.
// The lower case is ASCII (README KD-2), NFC stays on the host (LG-19). KIND_BY_EXT is one fixed table per kind, its
// entries compared directly against the name bytes (STRCOPY-F1: no text-constant fn per element). The substring search
// is a byte loop (LMAPCA-G1). The fns are in the same order as root.pruv.
#![allow(dead_code)]

fn is_upper(b: u8) -> bool {
    b >= 65 && b <= 90
}

// out + t[lo..hi] with ASCII upper case lowered (KD-2)
fn push_lower(mut out: String, t: &str, lo: usize, hi: usize) -> String {
    let b = t.as_bytes();
    let mut a = lo;
    let mut k = lo;
    while k < hi {
        if is_upper(b[k]) {
            out.push_str(&t[a..k]);
            out.push((b[k] + 32) as char);
            a = k + 1;
        }
        k += 1;
    }
    out.push_str(&t[a..hi]);
    out
}

// split('.').pop(): the start of the text after the last '.', 0 when there is none
fn ext_start(name: &str) -> usize {
    let b = name.as_bytes();
    let mut k = b.len();
    while k > 0 && b[k - 1] != 46 {
        k -= 1;
    }
    k
}

// fileExt (l15)
pub fn file_ext(name: &str) -> String {
    let lo = ext_start(name);
    push_lower(String::with_capacity(name.len() - lo), name, lo, name.len())
}

// name[lo..].toLowerCase() === entry for a lower-case ASCII entry
fn ext_is(name: &str, lo: usize, entry: &str) -> bool {
    let b = name.as_bytes();
    let e = entry.as_bytes();
    if b.len() - lo != e.len() {
        return false;
    }
    let mut k = 0;
    while k < e.len() {
        let mut c = b[lo + k];
        if is_upper(c) {
            c += 32;
        }
        if c != e[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn listed<const N: usize>(table: [&str; N], name: &str, lo: usize) -> bool {
    let mut i = 0;
    while i < table.len() {
        if ext_is(name, lo, table[i]) {
            return true;
        }
        i += 1;
    }
    false
}

// fileKind (l19) over KIND_BY_EXT (l2), one table per kind in the TS order
pub fn file_kind(name: &str) -> String {
    let image: [&str; 13] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "heic", "avif", "tiff", "tif", "jfif"];
    let video: [&str; 7] = ["mp4", "mov", "webm", "mkv", "avi", "m4v", "ogv"];
    let audio: [&str; 9] = ["mp3", "wav", "m4a", "ogg", "flac", "aac", "opus", "oga", "weba"];
    let doc: [&str; 12] = ["md", "txt", "pdf", "docx", "doc", "csv", "xlsx", "xls", "rtf", "odt", "ppt", "pptx"];
    let code: [&str; 30] = [
        "js", "ts", "jsx", "tsx", "py", "go", "rs", "rb", "java", "c", "cpp", "h", "hpp", "sh", "zsh", "bash", "json",
        "yaml", "yml", "toml", "html", "css", "scss", "sql", "xml", "php", "swift", "kt", "dart", "lua",
    ];
    let lo = ext_start(name);
    if listed(image, name, lo) {
        return String::from("image");
    }
    if listed(video, name, lo) {
        return String::from("video");
    }
    if listed(audio, name, lo) {
        return String::from("audio");
    }
    if listed(doc, name, lo) {
        return String::from("doc");
    }
    if listed(code, name, lo) {
        return String::from("code");
    }
    String::from("other")
}

// normalizeQuery (l23): the host passes NFC text (LG-19), the lower case is ASCII (KD-2)
pub fn normalize_query(value: &str) -> String {
    push_lower(String::with_capacity(value.len()), value, 0, value.len())
}

// text.includes(part) as a byte search (LMAPCA-G1)
fn contains(text: &str, part: &str) -> bool {
    let t = text.as_bytes();
    let p = part.as_bytes();
    if p.len() > t.len() {
        return false;
    }
    let mut at = 0;
    while at + p.len() <= t.len() {
        let mut k = 0;
        while k < p.len() && t[at + k] == p[k] {
            k += 1;
        }
        if k == p.len() {
            return true;
        }
        at += 1;
    }
    false
}

// matchesFileName (l27)
pub fn matches_file_name(name: &str, query: &str) -> bool {
    if query.len() == 0 {
        return true;
    }
    let n = normalize_query(name);
    let q = normalize_query(query);
    contains(&n, &q)
}

pub struct FilterCodes {
    pub source: i64,
    pub kind: i64,
    pub hide_broken: bool,
}

pub fn base_filter() -> FilterCodes {
    FilterCodes { source: 0, kind: 0, hide_broken: false }
}

pub fn search_filter_codes(kind: i64) -> FilterCodes {
    let mut source = 0;
    let mut file_kind = 0;
    if kind == 1 || kind == 2 { source = kind; }
    if kind == 3 { file_kind = 3; }
    FilterCodes { source, kind: file_kind, hide_broken: false }
}

pub fn kind_matches(kind: i64, item_kind: i64, name: &str) -> bool {
    if kind == 1 { return item_kind == 0; }
    if kind == 2 { return item_kind == 1; }
    if kind == 3 { return file_kind(name) == "image"; }
    true
}

fn ascii_space(byte: u8) -> bool {
    byte == 32 || (byte >= 9 && byte <= 13)
}

fn trim_start(query: &str) -> usize {
    let mut lo = 0;
    while lo < query.len() && ascii_space(query.as_bytes()[lo]) {
        lo += 1;
    }
    lo
}

fn trim_end(query: &str, lo: usize) -> usize {
    let mut hi = query.len();
    while hi > lo && ascii_space(query.as_bytes()[hi - 1]) {
        hi -= 1;
    }
    hi
}

pub fn filtering(query: &str, kind: i64) -> bool {
    trim_start(query) < query.len() || kind != 0
}

pub fn search_key(query: &str, kind: i64) -> String {
    let lo = trim_start(query);
    let hi = trim_end(query, lo);
    let mut text = "";
    if kind == 1 { text = "attachment"; }
    if kind == 2 { text = "result"; }
    if kind == 3 { text = "image"; }
    let mut out = String::with_capacity(hi - lo + 1 + text.len());
    out.push_str(&query[lo..hi]);
    out.push_str("\n");
    out.push_str(text);
    out
}

pub fn visible_indexes(names: &[String], item_kinds: &[i64], query: &str, kind: i64,
                       found_current: bool) -> Vec<i64> {
    let scan = filtering(query, kind);
    let mut out = Vec::with_capacity(names.len());
    let mut i = 0;
    while i < names.len() {
        if !scan || (kind_matches(kind, item_kinds[i], &names[i])
            && (found_current || matches_file_name(&names[i], query))) {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

pub fn bucket_of(via_code: i64, group_by_file: bool) -> i64 {
    if via_code == 1 { return 0; }
    if via_code == 2 { return 1; }
    if group_by_file { return 3; }
    2
}

pub fn placeholder_needed(has_last: bool, filtering: bool, has_group: bool, last_active: bool) -> bool {
    has_last && !filtering && !has_group && last_active
}

pub fn last_fields_applied(has_last: bool, filtering: bool, has_group: bool, last_active: bool) -> bool {
    has_last && !filtering && (has_group || last_active)
}

pub fn group_shown(position: i64, item_count: i64) -> bool {
    position == 0 || item_count > 0
}

pub fn problem_code(problem_in: i64, available: bool, has_note: bool, item_kind: i64,
                    has_turn_status: bool, turn_active: bool, name: &str, has_size: bool, size: i64) -> i64 {
    if problem_in == 1 { return 2; }
    if !available && has_note && problem_in != 2 { return 2; }
    if !available || problem_in == 2 {
        if item_kind == 1 && has_turn_status && turn_active { return 1; }
        return 3;
    }
    if file_kind(name) == "image" && file_ext(name) != "svg" && has_size && size > 20 * 1024 * 1024 {
        return 4;
    }
    0
}

fn separator(byte: u8) -> bool {
    byte == 47 || byte == 92
}

fn has_prefix(root: &str, base: usize, path: &str) -> bool {
    let mut i = 0;
    while i < base {
        if root.as_bytes()[i] != path.as_bytes()[i] { return false; }
        i += 1;
    }
    true
}

pub fn relative_in(root: &str, path: &str) -> String {
    let mut base = root.len();
    while base > 0 && separator(root.as_bytes()[base - 1]) {
        base -= 1;
    }
    if base == 0 || path.len() <= base || !separator(path.as_bytes()[base])
        || !has_prefix(root, base, path) {
        return String::new();
    }
    let start = base + 1;
    let mut out = String::with_capacity(path.len() - start);
    let mut lo = start;
    let mut i = start;
    while i < path.len() {
        if path.as_bytes()[i] == 92 {
            out.push_str(&path[lo..i]);
            out.push_str("/");
            lo = i + 1;
        }
        i += 1;
    }
    out.push_str(&path[lo..]);
    out
}

pub fn version_eligible(item_kind: i64, via_generated: bool, has_turn_id: bool,
                        available: bool, change_code: i64) -> bool {
    item_kind == 1 && !via_generated && has_turn_id && available
        && (change_code == 1 || change_code == 2)
}

pub fn version_key(folder: &str, rel: &str, turn_id: &str) -> String {
    let mut out = String::with_capacity(folder.len() + rel.len() + turn_id.len() + 2);
    out.push_str(folder);
    out.push_str("\n");
    out.push_str(rel);
    out.push_str("\n");
    out.push_str(turn_id);
    out
}
