// LMAP-ACQ (re-port of LMAP-CD) hand Rust: Lair dc75b4738 src/shared/file-types.ts (whole file: KIND_BY_EXT, fileExt, fileKind,
// normalizeQuery, matchesFileName), written first. Text is UTF-8 and is scanned as bytes; every table entry is ASCII.
// The lower case is ASCII (README KD-2), NFC stays on the host (LG-19). KIND_BY_EXT is one fixed table per kind, its
// entries compared directly against the name bytes (STRCOPY-F1: no text-constant fn per element). The substring search
// is a byte loop (LMAPCA-G1). The fns are in the same order as root.pruv.
#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Image,
    Video,
    Audio,
    Doc,
    Code,
    Other,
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

// fileExt (l18)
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

// fileKind (l22) over KIND_BY_EXT (l2), one table per kind in the TS order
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

// normalizeQuery (l26): the host passes NFC text (LG-19), the lower case is ASCII (KD-2)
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

// matchesFileName (l30)
pub fn matches_file_name(name: &str, query: &str) -> bool {
    if query.len() == 0 {
        return true;
    }
    let n = normalize_query(name);
    let q = normalize_query(query);
    contains(&n, &q)
}
