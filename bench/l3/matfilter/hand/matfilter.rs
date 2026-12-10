// LMAP-ACP hand Rust: Lair dc75b4738 src/shared/file-types.ts (kind table and four fns) and the judged ranges of
// src/renderer/work-materials.ts, written first. Text is UTF-8 and is scanned as bytes; every table entry is ASCII.
// The lower case is ASCII (README KD-2), NFC stays on the host (LG-19). KIND_BY_EXT is one fixed table per kind, its
// entries compared directly against the name bytes (STRCOPY-F1: no text-constant fn per element). The substring search
// is a byte loop (LMAPCA-G1). The fns and types are in the same order as root.pruv.
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq)]
pub enum FileKind { Image, Video, Audio, Doc, Code, Other }

#[derive(Clone, Copy, PartialEq)]
pub enum KindFilter { All, Attachment, Result, Image }

#[derive(Clone, Copy, PartialEq)]
pub enum SourceFilter { All, Attachment, Result }

#[derive(Clone, Copy, PartialEq)]
pub enum ItemKind { Attachment, Result }

#[derive(Clone, Copy, PartialEq)]
pub enum Via { Steer, Queue, Pending, Generated }

#[derive(Clone, Copy, PartialEq)]
pub enum GroupBy { Turn, File }

#[derive(Clone, Copy, PartialEq)]
pub enum Bucket { Pending, Queue, Turn, File }

#[derive(Clone, Copy, PartialEq)]
pub enum ItemProblem { Missing, Denied }

#[derive(Clone, Copy, PartialEq)]
pub enum Problem { Preparing, Denied, Missing, Unsupported }

#[derive(Clone, Copy, PartialEq)]
pub enum Change { Added, Modified }

pub struct Filter {
    pub source: SourceFilter,
    pub kind: Option<FileKind>,
    pub hide_broken: bool,
}

pub struct Item {
    pub name: String,
    pub kind: ItemKind,
}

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

// fileExt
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

// fileKind over KIND_BY_EXT, one table per kind in the TS order
pub fn file_kind(name: &str) -> FileKind {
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
        return FileKind::Image;
    }
    if listed(video, name, lo) {
        return FileKind::Video;
    }
    if listed(audio, name, lo) {
        return FileKind::Audio;
    }
    if listed(doc, name, lo) {
        return FileKind::Doc;
    }
    if listed(code, name, lo) {
        return FileKind::Code;
    }
    FileKind::Other
}

// normalizeQuery: the host passes NFC text (LG-19), the lower case is ASCII (KD-2)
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

// matchesFileName
pub fn matches_file_name(name: &str, query: &str) -> bool {
    if query.len() == 0 {
        return true;
    }
    // the same bound as root.pruv (LMAPACP-G1)
    if name.len() > 1099511627000 {
        return false;
    }
    let n = normalize_query(name);
    let q = normalize_query(query);
    contains(&n, &q)
}

pub fn base_filter() -> Filter {
    Filter { source: SourceFilter::All, kind: None, hide_broken: false }
}

pub fn search_filter(kind: KindFilter) -> Filter {
    let mut source = SourceFilter::All;
    let mut file_kind: Option<FileKind> = None;
    if kind == KindFilter::Attachment { source = SourceFilter::Attachment; }
    if kind == KindFilter::Result { source = SourceFilter::Result; }
    if kind == KindFilter::Image { file_kind = Some(FileKind::Image); }
    Filter { source, kind: file_kind, hide_broken: false }
}

pub fn kind_matches(filter: KindFilter, item: ItemKind, name: &str) -> bool {
    if filter == KindFilter::Attachment { return item == ItemKind::Attachment; }
    if filter == KindFilter::Result { return item == ItemKind::Result; }
    if filter == KindFilter::Image { return file_kind(name) == FileKind::Image; }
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

pub fn filtering(query: &str, kind: KindFilter) -> bool {
    trim_start(query) < query.len() || kind != KindFilter::All
}

pub fn search_key(query: &str, kind: KindFilter) -> String {
    let lo = trim_start(query);
    let hi = trim_end(query, lo);
    let mut text = "";
    if kind == KindFilter::Attachment { text = "attachment"; }
    if kind == KindFilter::Result { text = "result"; }
    if kind == KindFilter::Image { text = "image"; }
    let mut out = String::with_capacity(hi - lo + 1 + text.len());
    out.push_str(&query[lo..hi]);
    out.push_str("\n");
    out.push_str(text);
    out
}

pub fn visible_indexes(items: &[Item], query: &str, kind: KindFilter, found_current: bool) -> Vec<usize> {
    let scan = filtering(query, kind);
    let n = items.len();
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let it = &items[i];
        let name: &str = &it.name;
        if !scan || (kind_matches(kind, it.kind, name) && (found_current || matches_file_name(name, query))) {
            out.push(i);
        }
        i += 1;
    }
    out
}

pub fn bucket_of(via: Option<Via>, group: GroupBy) -> Bucket {
    match via {
        Some(v) => {
            if v == Via::Pending { return Bucket::Pending; }
            if v == Via::Queue { return Bucket::Queue; }
        }
        None => {}
    }
    if group == GroupBy::File { return Bucket::File; }
    Bucket::Turn
}

pub fn placeholder_needed(has_last: bool, filtering: bool, has_group: bool, last_active: bool) -> bool {
    has_last && !filtering && !has_group && last_active
}

pub fn last_fields_applied(has_last: bool, filtering: bool, has_group: bool, last_active: bool) -> bool {
    has_last && !filtering && (has_group || last_active)
}

pub fn group_shown(position: usize, item_count: usize) -> bool {
    position == 0 || item_count > 0
}

pub fn problem_of(problem: Option<ItemProblem>, available: bool, has_note: bool, kind: ItemKind,
                  turn_running: bool, name: &str, size: Option<usize>) -> Option<Problem> {
    if problem == Some(ItemProblem::Denied) { return Some(Problem::Denied); }
    if !available && has_note && problem != Some(ItemProblem::Missing) { return Some(Problem::Denied); }
    if !available || problem == Some(ItemProblem::Missing) {
        if kind == ItemKind::Result && turn_running { return Some(Problem::Preparing); }
        return Some(Problem::Missing);
    }
    match size {
        Some(s) => {
            if file_kind(name) == FileKind::Image && file_ext(name) != "svg" && s > 20 * 1024 * 1024 {
                return Some(Problem::Unsupported);
            }
        }
        None => {}
    }
    None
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

pub fn version_eligible(kind: ItemKind, via: Option<Via>, has_turn_id: bool,
                        available: bool, change: Option<Change>) -> bool {
    kind == ItemKind::Result && via != Some(Via::Generated) && has_turn_id && available
        && (change == Some(Change::Added) || change == Some(Change::Modified))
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
